use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub struct MugiAssets;

const ASSET_PATHS: &[&str] = &[
    "browsers/edge.svg",
    "browsers/chrome.svg",
    "browsers/firefox.svg",
    "icon.png",
    // Site & brand icons
    "icons/mugi.svg",
    "icons/mugi-wordmark.svg",
    "icons/forma.svg",
    "icons/arena.svg",
    "icons/awwwards.svg",
    "icons/dribbble.svg",
    "icons/figma.svg",
    "icons/framer.svg",
    "icons/github.svg",
    "icons/gmail.svg",
    "icons/google.svg",
    "icons/linear.svg",
    "icons/medium.svg",
    "icons/notion.svg",
    "icons/microsoftbing.svg",
    "icons/duckduckgo.svg",
    "icons/baidu.svg",
    "icons/claude.svg",
    "icons/perplexity.svg",
    "icons/grok.svg",
    "icons/metaso.png",
    "icons/felo.jpg",
    "icons/copilot.svg",
    "icons/openai.svg",
    "icons/pinterest.svg",
    "icons/unsplash.svg",
    "icons/wikipedia.svg",
    // UI icons
    "icons/ui/volume.svg",
    "icons/ui/back-10.svg",
    "icons/ui/ahead-10.svg",
    "icons/ui/mute.svg",
    "icons/ui/play.svg",
    "icons/ui/pause.svg",
    "icons/ui/audio.svg",
    "icons/ui/video.svg",
    "icons/ui/file.svg",
    "icons/ui/private.svg",
    "icons/ui/window.svg",
    "icons/ui/archive.svg",
    "icons/ui/arrow-left.svg",
    "icons/ui/arrow-right.svg",
    "icons/ui/arrow-up-right.svg",
    "icons/ui/book-open.svg",
    "icons/ui/box.svg",
    "icons/ui/briefcase.svg",
    "icons/ui/check.svg",
    "icons/ui/chevron-down.svg",
    "icons/ui/chevron-right.svg",
    "icons/ui/circle.svg",
    "icons/ui/circle-plus.svg",
    "icons/ui/code-xml.svg",
    "icons/ui/columns-2.svg",
    "icons/ui/copy.svg",
    "icons/ui/corner-down-left.svg",
    "icons/ui/download.svg",
    "icons/ui/ellipsis.svg",
    "icons/ui/external-link.svg",
    "icons/ui/folder.svg",
    "icons/ui/folder-closed.svg",
    "icons/ui/folder-open.svg",
    "icons/ui/folder-open-outline.svg",
    "icons/ui/folder-plus.svg",
    "icons/ui/git-fork.svg",
    "icons/ui/globe-2.svg",
    "icons/ui/house.svg",
    "icons/ui/keyboard.svg",
    "icons/ui/link-2.svg",
    "icons/ui/maximize-2.svg",
    "icons/ui/minimize-2.svg",
    "icons/ui/minus.svg",
    "icons/ui/moon.svg",
    "icons/ui/key.svg",
    "icons/ui/mountain.svg",
    "icons/ui/orbit.svg",
    "icons/ui/palette.svg",
    "icons/ui/panel-left.svg",
    "icons/ui/panel-top-close.svg",
    "icons/ui/panel-top-open.svg",
    "icons/ui/pencil.svg",
    "icons/ui/pin.svg",
    "icons/ui/pin-off.svg",
    "icons/ui/plus.svg",
    "icons/ui/rotate-ccw.svg",
    "icons/ui/rotate-cw.svg",
    "icons/ui/search.svg",
    "icons/ui/slide-left.svg",
    "icons/ui/slide-right.svg",
    "icons/ui/sliders-horizontal.svg",
    "icons/ui/square-stack.svg",
    "icons/ui/star.svg",
    "icons/ui/star-filled.svg",
    "icons/ui/trash-2.svg",
    "icons/ui/win-close.svg",
    "icons/ui/win-max.svg",
    "icons/ui/win-min.svg",
    "icons/ui/win-restore.svg",
    "icons/ui/x.svg",
    "icons/ui/zoom-in.svg",
    // Photos
    "photos/books.webp",
    "photos/court.webp",
    "photos/lake.webp",
    "photos/lamp.webp",
    "photos/mountain.webp",
    "photos/shore.webp",
    "photos/sora.webp",
    "photos/sora-vertical.webp",
    "photos/vault.webp",
];

impl AssetSource for MugiAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "browsers/edge.svg" => Some(include_bytes!("../assets/browsers/edge.svg")),
            "browsers/chrome.svg" => Some(include_bytes!("../assets/browsers/chrome.svg")),
            "browsers/firefox.svg" => Some(include_bytes!("../assets/browsers/firefox.svg")),
            "icon.png" => Some(include_bytes!("../icon.png")),
            // Site & brand icons
            "icons/mugi-wordmark.svg" => Some(include_bytes!("../assets/icons/mugi-wordmark.svg")),
            "icons/mugi.svg" => Some(include_bytes!("../assets/icons/mugi.svg")),
            "icons/forma.svg" => Some(include_bytes!("../assets/icons/forma.svg")),
            "icons/arena.svg" => Some(include_bytes!("../assets/icons/arena.svg")),
            "icons/awwwards.svg" => Some(include_bytes!("../assets/icons/awwwards.svg")),
            "icons/dribbble.svg" => Some(include_bytes!("../assets/icons/dribbble.svg")),
            "icons/figma.svg" => Some(include_bytes!("../assets/icons/figma.svg")),
            "icons/framer.svg" => Some(include_bytes!("../assets/icons/framer.svg")),
            "icons/github.svg" => Some(include_bytes!("../assets/icons/github.svg")),
            "icons/gmail.svg" => Some(include_bytes!("../assets/icons/gmail.svg")),
            "icons/google.svg" => Some(include_bytes!("../assets/icons/google.svg")),
            "icons/linear.svg" => Some(include_bytes!("../assets/icons/linear.svg")),
            "icons/medium.svg" => Some(include_bytes!("../assets/icons/medium.svg")),
            "icons/notion.svg" => Some(include_bytes!("../assets/icons/notion.svg")),
            "icons/microsoftbing.svg" => Some(include_bytes!("../assets/icons/microsoftbing.svg")),
            "icons/duckduckgo.svg" => Some(include_bytes!("../assets/icons/duckduckgo.svg")),
            "icons/baidu.svg" => Some(include_bytes!("../assets/icons/baidu.svg")),
            "icons/claude.svg" => Some(include_bytes!("../assets/icons/claude.svg")),
            "icons/perplexity.svg" => Some(include_bytes!("../assets/icons/perplexity.svg")),
            "icons/grok.svg" => Some(include_bytes!("../assets/icons/grok.svg")),
            "icons/metaso.png" => Some(include_bytes!("../assets/icons/metaso.png")),
            "icons/felo.jpg" => Some(include_bytes!("../assets/icons/felo.jpg")),
            "icons/copilot.svg" => Some(include_bytes!("../assets/icons/copilot.svg")),
            "icons/openai.svg" => Some(include_bytes!("../assets/icons/openai.svg")),
            "icons/pinterest.svg" => Some(include_bytes!("../assets/icons/pinterest.svg")),
            "icons/unsplash.svg" => Some(include_bytes!("../assets/icons/unsplash.svg")),
            "icons/wikipedia.svg" => Some(include_bytes!("../assets/icons/wikipedia.svg")),
            // UI icons
            "icons/ui/volume.svg" => Some(include_bytes!("../assets/icons/ui/volume.svg")),
            "icons/ui/back-10.svg" => Some(include_bytes!("../assets/icons/ui/back-10.svg")),
            "icons/ui/ahead-10.svg" => Some(include_bytes!("../assets/icons/ui/ahead-10.svg")),
            "icons/ui/mute.svg" => Some(include_bytes!("../assets/icons/ui/mute.svg")),
            "icons/ui/play.svg" => Some(include_bytes!("../assets/icons/ui/play.svg")),
            "icons/ui/pause.svg" => Some(include_bytes!("../assets/icons/ui/pause.svg")),
            "icons/ui/audio.svg" => Some(include_bytes!("../assets/icons/ui/audio.svg")),
            "icons/ui/video.svg" => Some(include_bytes!("../assets/icons/ui/video.svg")),
            "icons/ui/file.svg" => Some(include_bytes!("../assets/icons/ui/file.svg")),
            "icons/ui/private.svg" => Some(include_bytes!("../assets/icons/ui/private.svg")),
            "icons/ui/window.svg" => Some(include_bytes!("../assets/icons/ui/window.svg")),
            "icons/ui/archive.svg" => Some(include_bytes!("../assets/icons/ui/archive.svg")),
            "icons/ui/arrow-left.svg" => Some(include_bytes!("../assets/icons/ui/arrow-left.svg")),
            "icons/ui/arrow-right.svg" => {
                Some(include_bytes!("../assets/icons/ui/arrow-right.svg"))
            }
            "icons/ui/arrow-up-right.svg" => {
                Some(include_bytes!("../assets/icons/ui/arrow-up-right.svg"))
            }
            "icons/ui/book-open.svg" => Some(include_bytes!("../assets/icons/ui/book-open.svg")),
            "icons/ui/box.svg" => Some(include_bytes!("../assets/icons/ui/box.svg")),
            "icons/ui/briefcase.svg" => Some(include_bytes!("../assets/icons/ui/briefcase.svg")),
            "icons/ui/check.svg" => Some(include_bytes!("../assets/icons/ui/check.svg")),
            "icons/ui/chevron-down.svg" => {
                Some(include_bytes!("../assets/icons/ui/chevron-down.svg"))
            }
            "icons/ui/chevron-right.svg" => {
                Some(include_bytes!("../assets/icons/ui/chevron-right.svg"))
            }
            "icons/ui/circle.svg" => Some(include_bytes!("../assets/icons/ui/circle.svg")),
            "icons/ui/circle-plus.svg" => {
                Some(include_bytes!("../assets/icons/ui/circle-plus.svg"))
            }
            "icons/ui/code-xml.svg" => Some(include_bytes!("../assets/icons/ui/code-xml.svg")),
            "icons/ui/columns-2.svg" => Some(include_bytes!("../assets/icons/ui/columns-2.svg")),
            "icons/ui/copy.svg" => Some(include_bytes!("../assets/icons/ui/copy.svg")),
            "icons/ui/corner-down-left.svg" => {
                Some(include_bytes!("../assets/icons/ui/corner-down-left.svg"))
            }
            "icons/ui/download.svg" => Some(include_bytes!("../assets/icons/ui/download.svg")),
            "icons/ui/ellipsis.svg" => Some(include_bytes!("../assets/icons/ui/ellipsis.svg")),
            "icons/ui/external-link.svg" => {
                Some(include_bytes!("../assets/icons/ui/external-link.svg"))
            }
            "icons/ui/folder.svg" => Some(include_bytes!("../assets/icons/ui/folder.svg")),
            "icons/ui/folder-closed.svg" => {
                Some(include_bytes!("../assets/icons/ui/folder-closed.svg"))
            }
            "icons/ui/folder-open.svg" => {
                Some(include_bytes!("../assets/icons/ui/folder-open.svg"))
            }
            "icons/ui/folder-open-outline.svg" => {
                Some(include_bytes!("../assets/icons/ui/folder-open-outline.svg"))
            }
            "icons/ui/folder-plus.svg" => {
                Some(include_bytes!("../assets/icons/ui/folder-plus.svg"))
            }
            "icons/ui/git-fork.svg" => Some(include_bytes!("../assets/icons/ui/git-fork.svg")),
            "icons/ui/globe-2.svg" => Some(include_bytes!("../assets/icons/ui/globe-2.svg")),
            "icons/ui/house.svg" => Some(include_bytes!("../assets/icons/ui/house.svg")),
            "icons/ui/keyboard.svg" => Some(include_bytes!("../assets/icons/ui/keyboard.svg")),
            "icons/ui/link-2.svg" => Some(include_bytes!("../assets/icons/ui/link-2.svg")),
            "icons/ui/maximize-2.svg" => Some(include_bytes!("../assets/icons/ui/maximize-2.svg")),
            "icons/ui/minimize-2.svg" => Some(include_bytes!("../assets/icons/ui/minimize-2.svg")),
            "icons/ui/minus.svg" => Some(include_bytes!("../assets/icons/ui/minus.svg")),
            "icons/ui/moon.svg" => Some(include_bytes!("../assets/icons/ui/moon.svg")),
            "icons/ui/key.svg" => Some(include_bytes!("../assets/icons/ui/key.svg")),
            "icons/ui/mountain.svg" => Some(include_bytes!("../assets/icons/ui/mountain.svg")),
            "icons/ui/orbit.svg" => Some(include_bytes!("../assets/icons/ui/orbit.svg")),
            "icons/ui/palette.svg" => Some(include_bytes!("../assets/icons/ui/palette.svg")),
            "icons/ui/panel-left.svg" => Some(include_bytes!("../assets/icons/ui/panel-left.svg")),
            "icons/ui/panel-top-close.svg" => {
                Some(include_bytes!("../assets/icons/ui/panel-top-close.svg"))
            }
            "icons/ui/panel-top-open.svg" => {
                Some(include_bytes!("../assets/icons/ui/panel-top-open.svg"))
            }
            "icons/ui/pencil.svg" => Some(include_bytes!("../assets/icons/ui/pencil.svg")),
            "icons/ui/pin.svg" => Some(include_bytes!("../assets/icons/ui/pin.svg")),
            "icons/ui/pin-off.svg" => Some(include_bytes!("../assets/icons/ui/pin-off.svg")),
            "icons/ui/plus.svg" => Some(include_bytes!("../assets/icons/ui/plus.svg")),
            "icons/ui/rotate-ccw.svg" => Some(include_bytes!("../assets/icons/ui/rotate-ccw.svg")),
            "icons/ui/rotate-cw.svg" => Some(include_bytes!("../assets/icons/ui/rotate-cw.svg")),
            "icons/ui/search.svg" => Some(include_bytes!("../assets/icons/ui/search.svg")),
            "icons/ui/slide-left.svg" => Some(include_bytes!("../assets/icons/ui/slide-left.svg")),
            "icons/ui/slide-right.svg" => {
                Some(include_bytes!("../assets/icons/ui/slide-right.svg"))
            }
            "icons/ui/sliders-horizontal.svg" => {
                Some(include_bytes!("../assets/icons/ui/sliders-horizontal.svg"))
            }
            "icons/ui/square-stack.svg" => {
                Some(include_bytes!("../assets/icons/ui/square-stack.svg"))
            }
            "icons/ui/star.svg" => Some(include_bytes!("../assets/icons/ui/star.svg")),
            "icons/ui/star-filled.svg" => {
                Some(include_bytes!("../assets/icons/ui/star-filled.svg"))
            }
            "icons/ui/trash-2.svg" => Some(include_bytes!("../assets/icons/ui/trash-2.svg")),
            "icons/ui/win-close.svg" => Some(include_bytes!("../assets/icons/ui/win-close.svg")),
            "icons/ui/win-max.svg" => Some(include_bytes!("../assets/icons/ui/win-max.svg")),
            "icons/ui/win-min.svg" => Some(include_bytes!("../assets/icons/ui/win-min.svg")),
            "icons/ui/win-restore.svg" => {
                Some(include_bytes!("../assets/icons/ui/win-restore.svg"))
            }
            "icons/ui/x.svg" => Some(include_bytes!("../assets/icons/ui/x.svg")),
            "icons/ui/zoom-in.svg" => Some(include_bytes!("../assets/icons/ui/zoom-in.svg")),
            // Photos
            "photos/books.webp" => Some(include_bytes!("../assets/photos/books.webp")),
            "photos/court.webp" => Some(include_bytes!("../assets/photos/court.webp")),
            "photos/lake.webp" => Some(include_bytes!("../assets/photos/lake.webp")),
            "photos/lamp.webp" => Some(include_bytes!("../assets/photos/lamp.webp")),
            "photos/mountain.webp" => Some(include_bytes!("../assets/photos/mountain.webp")),
            "photos/shore.webp" => Some(include_bytes!("../assets/photos/shore.webp")),
            "photos/sora.webp" => Some(include_bytes!("../assets/photos/sora.webp")),
            "photos/sora-vertical.webp" => {
                Some(include_bytes!("../assets/photos/sora-vertical.webp"))
            }
            "photos/vault.webp" => Some(include_bytes!("../assets/photos/vault.webp")),
            _ => return quiet_editor::assets::Assets.load(path),
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ASSET_PATHS
            .iter()
            .filter(|p| p.starts_with(path))
            .copied()
            .map(Into::into)
            .collect())
    }
}
