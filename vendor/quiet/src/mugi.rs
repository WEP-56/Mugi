//! Mugi host. No Quiet application, cloud, update, telemetry, or tray startup.
use super::*;
pub use editor::view::{Editor, EditorEvent};
use model::{Block, BlockKind, RichText};
use std::path::Path;

pub fn sync_appearance(dark: bool, english: bool, cx: &App) {
    if !cx.has_global::<Installed>() {
        return;
    }
    let lang = if english {
        l10n::Lang::En
    } else {
        l10n::Lang::Zh
    };
    let mut p = prefs::prefs();
    if theme::dark() != dark || p.lang() != lang {
        p.set_lang(lang);
        p.appearance = if dark { "dark" } else { "light" }.into();
        prefs::apply(p);
        settings::sync_dark(cx);
    }
}

pub fn paper() -> gpui::Hsla {
    crate::theme::Theme::bg_body()
}

struct Installed;
impl Global for Installed {}

pub fn install(root: &Path, dark: bool, english: bool, cx: &mut App) {
    let first = !cx.has_global::<Installed>();
    if first {
        store::Store::set_active_dir(root);
        settings::install();
    }
    let mut p = prefs::prefs();
    p.set_lang(if english {
        l10n::Lang::En
    } else {
        l10n::Lang::Zh
    });
    p.appearance = if dark { "dark" } else { "light" }.into();
    p.usage_stats = Some(false);
    p.auto_update = false;
    p.crash_reports = false;
    p.remote_images = false;
    prefs::apply(p);
    if first {
        // Quiet maps macOS shortcuts to Windows. Leave the browser's bindings alone.
        let previous: Vec<_> = cx.key_bindings().borrow().bindings().cloned().collect();
        cx.clear_key_bindings();
        init_app(cx);
        shortcuts::init(cx);
        cx.bind_keys(previous);
        cx.set_global(Installed);
    }
    settings::sync_dark(cx);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Rich,
    Markdown,
}
pub use local_files::MARKDOWN_EXTS;
impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Rich => "xml",
            Self::Markdown => "md",
        }
    }
    pub fn of(path: &Path) -> Option<Self> {
        if local_files::opens_here(path) {
            Some(Self::Markdown)
        } else if path.extension()?.eq_ignore_ascii_case("xml") {
            Some(Self::Rich)
        } else {
            None
        }
    }
    pub fn open(
        self,
        path: &Path,
        raw: &str,
        w: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Entity<Editor>> {
        let text = raw.trim_start_matches('\u{feff}');
        let mut doc = markdown::parse_file("", "", None);
        match self {
            Self::Rich if !text.is_empty() => {
                let body = text.trim_start();
                anyhow::ensure!(
                    [
                        "<title>",
                        "<title ",
                        "<document>",
                        "<document ",
                        "<doc>",
                        "<doc ",
                        "<p>",
                        "<p "
                    ]
                    .iter()
                    .any(|prefix| body.starts_with(prefix)),
                    "Not a Quiet document"
                );
                doc = docxml::parse(text)?;
            }
            Self::Rich => {}
            Self::Markdown => doc = markdown::parse_file(text, "", path.parent()),
        }
        Ok(cx.new(|cx| {
            let mut e = Editor::new(doc, 0, None, w, cx);
            e.doc_id = path.to_string_lossy().into_owned();
            e.markdown = self != Self::Rich;
            e.core.markdown = e.markdown;
            e.no_comments = true;
            if self != Self::Rich {
                e.core.caret_to_end_of(e.core.doc.blocks[0].id);
            }
            e
        }))
    }

    pub fn encode(self, e: &Editor, path: &Path, original: &str) -> anyhow::Result<String> {
        let doc = &e.core.doc;
        let mut out = match self {
            Self::Rich => docxml::serialize(doc),
            Self::Markdown => {
                let front = markdown::front_matter(original.trim_start_matches('\u{feff}')).0;
                let mut body = markdown::write_file_with(
                    doc,
                    front,
                    &markdown::Options {
                        base: path.parent(),
                        original: Some(original.trim_start_matches('\u{feff}')),
                        ..Default::default()
                    },
                )
                .text;
                // Quiet normally delegates the file title to its workspace. Keep a
                // title typed here in the file, without renaming an external path.
                if !doc.title.is_empty() {
                    let offset = if body.starts_with(front) {
                        front.len()
                    } else {
                        0
                    };
                    body.insert_str(offset, &format!("# {}\n\n", doc.title.text));
                }
                body
            }
        };
        if original.contains("\r\n") {
            out = out.replace("\r\n", "\n").replace('\n', "\r\n");
        }
        if original.starts_with('\u{feff}') {
            out.insert(0, '\u{feff}');
        }
        Ok(out)
    }
}

pub fn quote(
    e: &mut Editor,
    text: &str,
    title: &str,
    url: &str,
    w: &mut Window,
    cx: &mut Context<Editor>,
) {
    if e.read_only {
        return;
    }
    {
        if e.core.sel.head.block == editor::core::TITLE {
            e.core.caret_to_end_of(e.core.doc.blocks[0].id);
        }
        let mut blocks = vec![
            Block::new(BlockKind::Quote, RichText::default())
                .with_children(text.lines().map(Block::text).collect()),
        ];
        let mut link = Block::text(if title.is_empty() { url } else { title });
        if let Some(run) = link.text.runs.first_mut() {
            run.marks.link = Some(url.to_owned());
        }
        blocks.push(link);
        blocks.push(Block::text(""));
        e.core.paste_blocks(blocks);
    }
    e.changed(w, cx);
    w.focus(&e.focus, cx);
}
pub fn simple_paragraph(b: &Block) -> bool {
    matches!(b.kind, BlockKind::Text)
}
