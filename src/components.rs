use gpui::{Div, Hsla, SharedString, Stateful, div, prelude::*, px, svg};

use crate::sites::{Site, SiteIcon};
use crate::theme::Theme;
use crate::workspace::SpaceIcon;

pub fn ui_icon(path: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn mugi_mark(size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path("icons/mugi.svg")
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn site_mark(icon: SiteIcon, size: f32, color: Hsla) -> impl IntoElement {
    let w = match icon {
        SiteIcon::Site(Site::Arena) => size + 1.0,
        _ => size,
    };
    svg()
        .path(icon.icon_path())
        .w(px(w))
        .h(px(size))
        .flex_none()
        .text_color(color)
}

pub fn site_mark_for_favorite(icon: SiteIcon, color: Hsla, compact: bool) -> impl IntoElement {
    let size = if compact {
        18.0
    } else {
        match icon {
            SiteIcon::Site(Site::Figma) | SiteIcon::Site(Site::Github) => 21.0,
            SiteIcon::Site(Site::Gmail) => 20.0,
            SiteIcon::Site(Site::Notion) => 19.0,
            _ => 20.0,
        }
    };
    site_mark(icon, size, color)
}

pub fn folder_mark(expanded: bool, color: Hsla) -> impl IntoElement {
    let path = if expanded {
        "icons/ui/folder-open.svg"
    } else {
        "icons/ui/folder-closed.svg"
    };
    svg()
        .path(path)
        .w(px(19.0))
        .h(px(18.0))
        .flex_none()
        .text_color(color)
}

pub fn space_mark(icon: SpaceIcon, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path(icon.icon_path())
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn kbd_badge(text: impl Into<SharedString>, color: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .text_size(px(11.5))
        .text_color(color)
        .child(text.into())
}

pub fn tool_button(
    id: impl Into<SharedString>,
    size: f32,
    radius: f32,
    color: Hsla,
    hover_color: Hsla,
    hover_bg: Hsla,
    pressed: bool,
    disabled: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id.into())
        .flex_none()
        .w(px(size))
        .h(px(size))
        .rounded(px(radius))
        .flex()
        .items_center()
        .justify_center()
        .text_color(color);

    if disabled {
        base.opacity(0.28)
    } else {
        let styled = if pressed { base.bg(hover_bg) } else { base };
        styled
            .cursor_pointer()
            .when(!pressed, |d| {
                d.child(crate::motion::hover_fill(radius, hover_bg))
            })
            .hover(move |s| s.text_color(hover_color))
            .active(|s| s.opacity(0.68))
    }
}

pub fn menu_switch(checked: bool, theme: &Theme) -> impl IntoElement {
    let track_bg = if checked { theme.ink } else { theme.muted };
    let knob_bg = theme.surface;
    div()
        .flex_none()
        .w(px(29.0))
        .h(px(16.0))
        .rounded(px(8.0))
        .p(px(3.0))
        .bg(track_bg)
        .flex()
        .items_center()
        .when(checked, |d| d.justify_end())
        .when(!checked, |d| d.justify_start())
        .child(div().size(px(10.0)).rounded(px(5.0)).bg(knob_bg))
}
