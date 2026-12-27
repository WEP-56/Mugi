mod library;
mod ui;
use crate::{MugiApp, Panel, i18n::tr, theme::Theme};
use anyhow::{Context as _, Result, ensure};
use gpui::{App, Context, Entity, Subscription, Window, prelude::*};
pub(crate) use library::Library;
// WebView2 handles accelerators synchronously on the UI thread.
thread_local! {pub(crate) static SHORTCUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };}
use library::{Entry, site};
use quiet_editor::{Editor, EditorEvent, Format};
use std::os::windows::ffi::OsStrExt;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use windows::{
    Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    },
    core::PCWSTR,
};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub badges: bool,
    pub split: bool,
    pub markdown: bool,
    pub drop_files: bool,
    pub slow_save: bool,
    pub read_only: std::collections::BTreeSet<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            badges: true,
            split: true,
            markdown: false,
            drop_files: true,
            slow_save: false,
            read_only: Default::default(),
        }
    }
}
impl Settings {
    fn reading(&self, path: &std::path::Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| self.read_only.contains(&ext.to_ascii_lowercase()))
    }
}

#[derive(Default)]
pub(crate) struct Notes {
    doc: Option<Open>,
    pub width: Option<f32>,
    generation: u64,
    filter: Option<String>,
    search: Option<Entity<crate::address_input::TextInput>>,
    query: String,
    error: bool,
    appearance: Option<(bool, bool)>,
    pub(crate) split_focus: bool,
}
struct Open {
    editor: Entity<Editor>,
    _listen: Subscription,
    entry: Entry,
    fmt: Format,
    source: Option<String>,
    anchor: String,
    full: bool,
    original: Option<String>,
    dirty: bool,
    timer: Option<gpui::Task<()>>,
}
impl Open {
    fn save(&mut self, cx: &mut App) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let e = self.editor.read(cx);
        let title = e.core.doc.title.text.trim();
        let title = if title.is_empty() {
            e.core
                .doc
                .blocks
                .iter()
                .map(|b| b.text.text.trim())
                .find(|s| !s.is_empty())
                .unwrap_or("")
        } else {
            title
        };
        let fresh = self.original.is_none();
        if fresh
            && title.is_empty()
            && e.core.doc.blocks.iter().all(|b| {
                b.text.is_empty() && b.children.is_empty() && quiet_editor::simple_paragraph(b)
            })
        {
            self.dirty = false;
            return Ok(());
        }
        if !title.is_empty() {
            self.entry.title = title.chars().take(80).collect();
        }
        if fresh {
            self.entry.path = library::available(&library::root()?, &self.entry.title, self.fmt);
        }
        let file = &self.entry.path;
        let content = self
            .fmt
            .encode(e, file, self.original.as_deref().unwrap_or(""))?;
        if Some(&content) != self.original.as_ref() {
            library::write(
                file,
                content.as_bytes(),
                Some(self.original.as_deref().map(str::as_bytes)),
            )?;
            self.original = Some(content);
        }
        cx.global_mut::<Library>().record(self.entry.clone())?;
        self.dirty = false;
        cx.refresh_windows();
        Ok(())
    }
}
impl Notes {
    pub fn focused(&self, w: &Window, cx: &App) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|d| d.full || d.editor.read(cx).focus.is_focused(w))
    }

    fn save_copy(&mut self, cx: &mut App) -> Result<()> {
        let Some(d) = &mut self.doc else {
            return Ok(());
        };
        let title = format!("{} ({})", d.entry.title, tr("副本"));
        let path = library::available(&library::root()?, &title, Format::Rich);
        let content = Format::Rich.encode(d.editor.read(cx), &path, "")?;
        library::write(&path, content.as_bytes(), Some(None))?;
        d.entry.path = path;
        d.entry.title = title;
        d.original = Some(content);
        d.fmt = Format::Rich;
        d.editor.update(cx, |e, _| {
            e.doc_id = d.entry.path.to_string_lossy().into_owned();
            e.markdown = false;
            e.core.markdown = false;
        });
        cx.global_mut::<Library>().record(d.entry.clone())?;
        d.dirty = false;
        self.error = false;
        cx.refresh_windows();
        Ok(())
    }
    pub fn full(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| d.full)
    }
    pub fn split(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| !d.full)
    }
    pub fn split_focused(&self) -> bool {
        self.split() && self.split_focus
    }
    pub fn flush(&mut self, cx: &mut App) -> bool {
        self.error = self.doc.as_mut().is_some_and(|d| {
            d.save(cx)
                .inspect_err(|err| tracing::warn!(%err, "note save failed"))
                .is_err()
        });
        !self.error
    }
}
fn recycle_note(path: &Path) -> Result<()> {
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    ensure!(
        code == 0 && !op.fAnyOperationsAborted.as_bool(),
        "Could not move note to Recycle Bin"
    );
    Ok(())
}
impl MugiApp {
    pub(crate) fn export_note(
        &mut self,
        source: PathBuf,
        as_note: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.notes_enabled() || !self.notes.flush(cx) {
            return;
        }
        let Some(entry) = cx
            .global::<Library>()
            .entries
            .iter()
            .find(|entry| entry.path == source)
            .cloned()
        else {
            return;
        };
        let start = if as_note {
            library::root().ok()
        } else {
            dirs::download_dir().or_else(|| source.parent().map(Path::to_path_buf))
        };
        let Some(start) = start else {
            self.show_notice(tr("无法选择保存位置"), None, cx);
            return;
        };
        let name = source
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        let pick = cx.prompt_for_new_path(&start, name.as_deref());
        cx.spawn_in(w, async move |weak, cx| {
            let result = pick.await;
            let _ = weak.update_in(cx, |a, w, cx| {
                if let Ok(Ok(Some(mut dest))) = result {
                    let expected = source
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default();
                    if dest.extension().is_none() {
                        dest.set_extension(expected);
                    }
                    if !dest
                        .extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case(expected))
                    {
                        a.show_notice(tr("另存时请保留原文件扩展名"), None, cx);
                        return;
                    }
                    if dest == source {
                        return;
                    }
                    if !a.notes.flush(cx) {
                        return;
                    }
                    let result = (|| -> Result<()> {
                        let content = std::fs::read(&source)?;
                        library::write(&dest, &content, Some(None))?;
                        if as_note {
                            let mut new = entry.clone();
                            new.path = dest.clone();
                            new.title = library::stem(&dest);
                            cx.global_mut::<Library>().record(new)?;
                            a.note_file(dest, w, cx);
                        } else {
                            a.show_notice(tr("笔记已导出"), None, cx);
                        }
                        Ok(())
                    })();
                    if let Err(err) = result {
                        tracing::warn!(%err,"note copy failed");
                        a.show_notice(tr("无法保存笔记副本"), None, cx);
                    }
                }
            });
        })
        .detach();
    }
    pub(crate) fn delete_note(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.notes_enabled() || !self.notes.flush(cx) {
            return;
        }
        if self
            .notes
            .doc
            .as_ref()
            .is_some_and(|doc| doc.entry.path == path)
            && !self.can_close_notes(cx)
        {
            self.show_notice(tr("请先处理笔记保存错误"), None, cx);
            return;
        }
        if !cx
            .global::<Library>()
            .entries
            .iter()
            .any(|entry| entry.path == path)
        {
            return;
        }
        if let Err(err) = recycle_note(&path) {
            tracing::warn!(%err,"note delete failed");
            self.show_notice(tr("无法将笔记移至回收站"), None, cx);
            return;
        }
        if self
            .notes
            .doc
            .as_ref()
            .is_some_and(|doc| doc.entry.path == path)
        {
            self.notes.doc = None;
        }
        if let Err(err) = cx.global_mut::<Library>().forget(&path) {
            tracing::warn!(%err,"note index update failed");
            self.show_notice(tr("已移至回收站，但笔记列表更新失败"), None, cx);
        } else {
            self.show_notice(tr("笔记已移至回收站"), None, cx);
        }
        cx.refresh_windows();
    }
    pub(crate) fn notes_enabled(&self) -> bool {
        !self.workspace.is_private() && self.workspace.preferences.notes.enabled
    }

    pub(crate) fn can_close_notes(&mut self, cx: &mut Context<Self>) -> bool {
        if self.notes.flush(cx) {
            return true;
        }
        self.close_panel(cx);
        if let Some(d) = &mut self.notes.doc {
            d.full = true;
        }
        cx.notify();
        false
    }

    pub(crate) fn close_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.notes.flush(cx) {
            self.notes.doc = None;
            w.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    pub(crate) fn focus_split_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // WebView2 is a native child HWND. GPUI's focus handle alone changes the
        // logical focus tree, while the browser child can keep receiving WM_CHAR.
        // Return native focus to the GPUI host before focusing the editor.
        if let Some(host) = self.active_host() {
            let _ = host.focus_parent();
        }
        self.notes.split_focus = true;
        if let Some(d) = &self.notes.doc {
            let editor = d.editor.clone();
            w.focus(&editor.read(cx).focus.clone(), cx);
            editor.update(cx, |editor, cx| editor.restart_blink(w, cx));
        }
        cx.notify();
    }

    pub(crate) fn find_note(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &self.notes.doc {
            d.editor.update(cx, |e, cx| e.open_find(false, w, cx));
        }
    }

    fn note_site(&self) -> Option<String> {
        if self.workspace.is_private() {
            return None;
        }
        site(self.workspace.active_tab()?.url())
    }
    fn side_allowed(&self) -> bool {
        self.workspace.layout().current_group().is_none()
            && self.note_site().is_some()
            && !self.activity.fullscreen.active()
    }
    pub(crate) fn reconcile_notes(&mut self, cx: &mut Context<Self>) {
        if !self.workspace.is_private() {
            SHORTCUT.set(self.workspace.preferences.notes.enabled);
        }
        if !self.notes_enabled() {
            if matches!(self.panel, Some(Panel::Notes)) {
                self.close_panel(cx);
            }
            if (self.notes.doc.is_some() || self.notes.search.is_some()) && self.notes.flush(cx) {
                self.notes = Notes::default();
            }
            return;
        }
        if !cx.has_global::<Library>() {
            cx.set_global(Library::load());
        }
        let Some(d) = &self.notes.doc else { return };
        let appearance = (
            Theme::for_mode(self.workspace.theme).is_dark(),
            crate::i18n::current() != 0,
        );
        if self.notes.appearance != Some(appearance) {
            quiet_editor::sync_appearance(appearance.0, appearance.1, cx);
            self.notes.appearance = Some(appearance);
        }
        if d.anchor != self.workspace.layout().active
            || !d.full && (!self.side_allowed() || self.note_site() != d.source)
        {
            if self.notes.flush(cx) {
                self.notes.doc = None
            } else if let Some(d) = &mut self.notes.doc {
                d.full = true;
            }
        }
    }
    pub(crate) fn new_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.notes_enabled() || self.in_setup() {
            return;
        }
        if self.workspace.preferences.notes.split
            && self.workspace.layout().current_group().is_some()
        {
            self.show_notice(tr("请先退出网页分屏"), None, cx);
            return;
        }
        let settings = &self.workspace.preferences.notes;
        let format = if settings.markdown {
            Format::Markdown
        } else {
            Format::Rich
        };
        self.show_note(None, format, settings.split && self.side_allowed(), w, cx);
    }
    fn show_note(
        &mut self,
        entry: Option<Entry>,
        format: Format,
        side: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.notes_enabled() || self.in_setup() {
            return;
        }
        if side && !self.side_allowed() {
            self.show_notice(tr("请先退出网页分屏"), None, cx);
            return;
        }
        if !self.notes.flush(cx) {
            cx.notify();
            return;
        }
        if let Some(d) = &mut self.notes.doc
            && entry.as_ref().is_some_and(|e| e.path == d.entry.path)
        {
            d.full = !side;
            self.notes.split_focus = side;
            if side {
                d.source = d.entry.site.clone();
            }
            w.focus(&d.editor.read(cx).focus.clone(), cx);
            self.close_panel(cx);
            cx.notify();
            return;
        }
        if let Err(err) = self.load_note(entry, format, side, w, cx) {
            tracing::warn!(%err,"note open failed");
            self.show_notice(tr("无法打开笔记，请检查格式或文件权限"), None, cx);
        }
    }
    fn load_note(
        &mut self,
        entry: Option<Entry>,
        format: Format,
        side: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let root = library::root()?;
        let source = if side { self.note_site() } else { None };
        let fresh = entry.is_none();
        let entry = entry.unwrap_or_else(|| Entry {
            title: tr("未命名笔记").into(),
            path: library::available(&root, tr("未命名笔记"), format),
            site: source.clone(),
        });
        let fmt = Format::of(&entry.path).context("Unsupported note type")?;
        let original = if fresh {
            None
        } else {
            ensure!(entry.path.is_file(), "Missing note");
            Some(std::fs::read_to_string(&entry.path)?)
        };
        quiet_editor::install(
            &root,
            Theme::for_mode(self.workspace.theme).is_dark(),
            crate::i18n::current() != 0,
            cx,
        );
        let editor = fmt.open(&entry.path, original.as_deref().unwrap_or_default(), w, cx)?;
        if !fresh && self.workspace.preferences.notes.reading(&entry.path) {
            editor.update(cx, |e, cx| e.set_read_only(true, cx));
        }
        if !fresh {
            cx.global_mut::<Library>().record(entry.clone())?;
        }
        let listen = cx.subscribe_in(&editor, w, |a, ed, ev: &EditorEvent, _, cx| {
            let Some(d) = &mut a.notes.doc else { return };
            if d.editor != *ed {
                return;
            }
            match ev {
                EditorEvent::Changed => {
                    d.dirty = true;
                    let delay = if a.workspace.preferences.notes.slow_save {
                        1500
                    } else {
                        450
                    };
                    d.timer = Some(cx.spawn(async move |weak, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(delay))
                            .await;
                        let _ = weak.update(cx, |a, cx| {
                            a.notes.flush(cx);
                            cx.notify()
                        });
                    }));
                    cx.notify();
                }
                EditorEvent::Save => {
                    a.notes.flush(cx);
                    cx.notify();
                }
                EditorEvent::FollowLink(url, _) if site(url).is_some() => cx.open_url(url),
                _ => {}
            }
        });
        self.close_panel(cx);
        self.notes.generation += 1;
        self.notes.split_focus = side;
        w.focus(&editor.read(cx).focus.clone(), cx);
        self.notes.doc = Some(Open {
            editor,
            _listen: listen,
            entry,
            fmt,
            source,
            anchor: self.workspace.layout().active.clone(),
            full: !side,
            original,
            dirty: false,
            timer: None,
        });
        self.peek = false;
        cx.notify();
        Ok(())
    }

    pub(crate) fn note_file(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if !self.notes_enabled() || Format::of(&path) != Some(Format::Markdown) {
            return;
        }
        if !cx.has_global::<Library>() {
            cx.set_global(Library::load());
        }
        let entry = cx
            .global::<Library>()
            .entries
            .iter()
            .find(|e| e.path == path)
            .cloned()
            .unwrap_or_else(|| Entry {
                title: library::stem(&path),
                path,
                site: None,
            });
        self.show_note(Some(entry), Format::Rich, false, w, cx);
    }
    fn pick_note(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let result = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("打开笔记").into()),
            extensions: Some(
                quiet_editor::MARKDOWN_EXTS
                    .into_iter()
                    .map(Into::into)
                    .collect(),
            ),
        });
        cx.spawn_in(w, async move |weak, cx| {
            if let Ok(Ok(Some(paths))) = result.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = weak.update_in(cx, |a, w, cx| a.note_file(path, w, cx));
            }
        })
        .detach();
    }

    fn quote_selection(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        use webview2_com::ExecuteScriptCompletedHandler;
        let Some(view) = self.active_host().and_then(|h| h.webview()) else {
            return;
        };
        let Some(tab) = self.workspace.active_tab() else {
            return;
        };
        let (url, id, title) = (tab.url().to_owned(), tab.id.clone(), tab.title().to_owned());
        let generation = self.notes.generation;
        let (tx, rx) = async_channel::bounded(1);
        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |hr, value| {
            if hr.is_ok() {
                let _ = tx.try_send(value);
            }
            Ok(())
        }));
        let script = windows_core::w!(
            "(()=>{const a=document.activeElement;if(a?.isContentEditable||/^(INPUT|TEXTAREA)$/.test(a?.tagName))return null;return [location.href,String(window.getSelection()).slice(0,100000)]})()"
        );
        if unsafe { view.ExecuteScript(script, &cb) }.is_err() {
            return;
        }
        cx.spawn_in(w, async move |weak, cx| {
            let Ok(value) = rx.recv().await else { return };
            let _ = weak.update_in(cx, |a, w, cx| {
                if a.notes.generation != generation
                    || a.workspace.layout().active != id
                    || !a.notes.split()
                    || a.workspace.active_tab().is_none_or(|t| t.url() != url)
                {
                    return;
                }
                let Ok((source, text)) = serde_json::from_str::<(String, String)>(&value) else {
                    return;
                };
                if text.trim().is_empty() {
                    a.show_notice(tr("请先选中网页文字"), None, cx);
                    return;
                }
                if source == url
                    && let Some(d) = &a.notes.doc
                {
                    d.editor.update(cx, |e, cx| {
                        quiet_editor::quote(e, &text, &title, &url, w, cx)
                    });
                }
            });
        })
        .detach();
    }
}

#[test]
fn notebook_preferences_and_formats() {
    let mut settings: Settings = serde_json::from_str("{}").unwrap();
    assert!(settings.enabled && settings.drop_files);
    settings.enabled = false;
    settings.read_only.insert("mdx".into());
    let restored: Settings =
        serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
    assert_eq!(restored, settings);
    assert!(restored.reading(std::path::Path::new("Page.MDX")));
    for ext in quiet_editor::MARKDOWN_EXTS {
        assert!(Format::of(std::path::Path::new(&format!("page.{ext}"))) == Some(Format::Markdown));
    }
    assert!(Format::of(std::path::Path::new("page.xml")) == Some(Format::Rich));
    for name in ["page.txt", "page.json", "page.html", "page.pdf"] {
        assert!(Format::of(std::path::Path::new(name)).is_none());
    }
}
