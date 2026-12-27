//! Only consume WebView keys for actions that belong to the shell. Native
//! accelerators still reach the focused page (print, save, find, F12, reload).
use crate::MugiApp;
use crate::i18n::tr;
use anyhow::{Context as _, Result};
use gpui::{Context, PathPromptOptions};
use std::path::{Component, Path};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows_core::{Interface, w};

// Retain the existing key codes. High bits distinguish Shift and Alt.
pub fn accelerator(key: u32, ctrl: bool, alt: bool, shift: bool) -> Option<u32> {
    match (ctrl, alt, shift, key) {
        (true, true, true, 0x25..=0x28) | (false, true, false, 0x75) => Some(0x400 | key),
        (false, false, false, 0x7a) => Some(key),
        (false, true, false, 0x44) => Some(0x4c), // Alt+D, like Ctrl+L
        (false, true, false, 0x31..=0x39 | 0x46) => Some(0x200 | key),
        (true, true, false, 0x25 | 0x27) => Some(0x300 | key),
        (
            true,
            false,
            true,
            9 | 0x2e | 0x42..=0x44 | 0x48 | 0x4c | 0x4d | 0x4e | 0x53 | 0x54 | 0xbb,
        ) => Some(0x100 | key),
        (
            true,
            false,
            false,
            9 | 0x30..=0x39 | 0x44 | 0x48 | 0x4a..=0x4c | 0x4e | 0x4f | 0x52 | 0x54 | 0x57 | 0xbc,
        ) => Some(key),
        _ => None,
    }
}

pub enum PageCommand {
    Print,
    Save,
    DevTools,
    HardReload,
}
impl PageCommand {
    fn run(self, view: ICoreWebView2) -> Result<()> {
        unsafe {
            match self {
                Self::Print => view
                    .cast::<ICoreWebView2_16>()?
                    .ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER)?,
                Self::Save => view.cast::<ICoreWebView2_25>()?.ShowSaveAsUI(
                    &ShowSaveAsUICompletedHandler::create(Box::new(|_, _| Ok(()))),
                )?,
                Self::DevTools => view.OpenDevToolsWindow()?,
                Self::HardReload => view.CallDevToolsProtocolMethod(
                    w!("Page.reload"),
                    w!(r#"{"ignoreCache":true}"#),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
                )?,
            }
        }
        Ok(())
    }
}

/// Accept picker and drop paths, plus explicitly validated Markdown launches. Keep
/// file URLs out of the URL protocol handler, pasted web links and suggestions.
pub fn local_url(path: &Path) -> Option<String> {
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return None;
    }
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "htm" | "html" | "xhtml" | "pdf" | "txt" | "json" | "xml" | "svg" | "jpg" | "jpeg"
        | "png" | "bmp" | "ico" | "gif" | "webp" | "avif" | "mp3" | "mp4" | "wav" | "ogg"
        | "webm" => {}
        _ if quiet_editor::Format::of(path) == Some(quiet_editor::Format::Markdown) => {}
        _ => return None,
    }
    Some(url::Url::from_file_path(path).ok()?.into())
}

impl MugiApp {
    pub fn page_command(&mut self, command: PageCommand, cx: &mut Context<Self>) {
        if self.editing.is_some() || self.panel.is_some() {
            return;
        }
        let Some(host) = self.active_host() else {
            return;
        };
        if let Err(error) = host
            .webview()
            .context("not ready")
            .and_then(|v| command.run(v))
        {
            tracing::warn!(%error, "WebView2 command unavailable");
            self.show_notice(tr("当前页面或 WebView2 版本不支持该操作"), None, cx);
        }
    }
    pub(crate) fn open_local(
        &mut self,
        url: &str,
        dropped: bool,
        w: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = url::Url::parse(url)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            && quiet_editor::Format::of(&path) == Some(quiet_editor::Format::Markdown)
        {
            if !self.notes_enabled() || self.in_setup() {
                self.show_notice(tr("当前窗口未启用记事本"), None, cx);
            } else if dropped && !self.workspace.preferences.notes.drop_files {
                self.show_notice(tr("已关闭拖入 Markdown 文件"), None, cx);
            } else {
                self.note_file(path, w, cx);
            }
            return;
        }
        self.go(url, crate::CommandMode::New, None, None, cx);
    }
    pub fn open_file(&mut self, w: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.in_setup() || self.editing.is_some() {
            return;
        }
        self.close_panel(cx);
        let space = self.workspace.current.clone();
        let selection = cx.prompt_for_paths(PathPromptOptions {
            extensions: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("打开").into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            let Ok(Ok(Some(paths))) = selection.await else {
                return;
            };
            let _ = weak.update_in(cx, |app, w, cx| {
                if space != app.workspace.current {
                    return;
                }
                if let Some(url) = paths.first().and_then(|p| local_url(p)) {
                    app.open_local(&url, false, w, cx);
                } else {
                    app.show_notice(tr("请选择本地网页、PDF、图片、文本或音视频文件"), None, cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_or_shell_owns_each_chord_once() {
        for key in [0x50, 0x53, 0x46, 0x74] {
            assert_eq!(accelerator(key, true, false, false), None);
        }
        assert_eq!(accelerator(0x7b, false, false, false), None);
        assert_eq!(accelerator(0x53, true, false, true), Some(0x153));
        assert_eq!(accelerator(0x48, true, false, false), Some(0x48));
        assert_eq!(accelerator(0x44, false, true, false), Some(0x4c));
        assert_eq!(accelerator(0x48, true, true, false), None);
        assert_eq!(accelerator(0x75, false, true, false), Some(0x475));
        for key in 0x25..=0x28 {
            assert_eq!(accelerator(key, true, true, true), Some(0x400 | key));
        }
        assert_eq!(accelerator(0x25, true, true, false), Some(0x325));
    }
    #[test]
    fn local_preview_paths_are_not_web_links() {
        let path = Path::new(r"C:\本地 目录\a#1.PDF");
        let file = local_url(path).unwrap();
        assert_eq!(
            url::Url::parse(&file).unwrap().to_file_path().unwrap(),
            path
        );
        assert!(crate::drag::link(&file).is_none());
        for path in [
            r"relative.htm",
            r"\\server\share\a.html",
            r"C:\fake.pdf.exe",
            r"C:\shortcut.lnk",
        ] {
            assert!(local_url(Path::new(path)).is_none());
        }
    }
}
