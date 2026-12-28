use gpui::{BoxShadow, Hsla, point, px, rgb};
use serde::{Deserialize, Serialize};

pub const FONT_UI: &str = "Segoe UI";
pub const FONT_DISPLAY: &str = "Segoe UI";
pub const FONT_SERIF: &str = "Georgia";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub mode: ThemeMode,
    pub ink: Hsla,
    pub muted: Hsla,
    pub frame: Hsla,
    pub surface: Hsla,
    pub hover: Hsla,
    pub address_bg: Hsla,
    pub address_hover_bg: Hsla,
    pub favorite_bg: Hsla,
    pub caption_corner_bg: Hsla,
    pub backdrop: Hsla,
    pub danger: Hsla,
    pub selection_bg: Hsla,
}

impl Theme {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn light() -> Self {
        let ink: Hsla = rgb(0x191919).into();
        let muted: Hsla = rgb(0x686868).into();
        let frame: Hsla = rgb(0xefefef).into();
        let surface: Hsla = rgb(0xffffff).into();
        Self {
            mode: ThemeMode::Light,
            ink,
            muted,
            frame,
            surface,
            hover: ink.opacity(0.07),
            address_bg: surface.opacity(0.68),
            address_hover_bg: surface.opacity(0.90),
            favorite_bg: surface.opacity(0.72),
            caption_corner_bg: surface.opacity(0.78),
            backdrop: gpui::hsla(0.0, 0.0, 0.0, 0.22),
            danger: rgb(0xc42b1c).into(),
            selection_bg: ink.opacity(0.18),
        }
    }

    pub fn dark() -> Self {
        let ink: Hsla = rgb(0xf0f0f1).into();
        let muted: Hsla = rgb(0xadaeb2).into();
        let frame: Hsla = rgb(0x1b1b1d).into();
        let surface: Hsla = rgb(0x39393c).into();
        Self {
            mode: ThemeMode::Dark,
            ink,
            muted,
            frame,
            surface,
            hover: ink.opacity(0.07),
            address_bg: surface.opacity(0.68),
            address_hover_bg: surface.opacity(0.90),
            favorite_bg: surface.opacity(0.72),
            caption_corner_bg: surface.opacity(0.78),
            backdrop: gpui::hsla(0.0, 0.0, 0.0, 0.44),
            danger: rgb(0xf87171).into(),
            selection_bg: ink.opacity(0.22),
        }
    }

    pub fn is_dark(&self) -> bool {
        self.mode == ThemeMode::Dark
    }

    pub fn shadow(&self) -> Vec<BoxShadow> {
        let (a1, a2) = if self.is_dark() {
            (0.12, 0.08)
        } else {
            (0.045, 0.035)
        };
        vec![
            BoxShadow {
                color: gpui::hsla(0.0, 0.0, 0.0, a1),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(4.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: gpui::hsla(0.0, 0.0, 0.0, a2),
                offset: point(px(0.0), px(3.0)),
                blur_radius: px(12.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }

    pub fn float_shadow(&self) -> Vec<BoxShadow> {
        let (a1, a2) = if self.is_dark() {
            (0.22, 0.32)
        } else {
            (0.08, 0.13)
        };
        vec![
            BoxShadow {
                color: gpui::hsla(0.0, 0.0, 0.0, a1),
                offset: point(px(0.0), px(3.0)),
                blur_radius: px(14.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: gpui::hsla(0.0, 0.0, 0.0, a2),
                offset: point(px(0.0), px(15.0)),
                blur_radius: px(48.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }

    pub fn page_shadow(&self, split: bool, focused: bool) -> Vec<BoxShadow> {
        // A short contact shadow around all four edges, plus a soft downward falloff.
        let layer = |dy, blur, dark, light| BoxShadow {
            color: gpui::hsla(0., 0., 0., if self.is_dark() { dark } else { light }),
            offset: point(px(0.), px(dy)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        };
        match (split, focused) {
            (true, true) => vec![layer(1., 5., 0.20, 0.07), layer(5., 18., 0.26, 0.12)],
            (true, false) => vec![layer(0., 4., 0.10, 0.035), layer(2., 12., 0.10, 0.035)],
            _ => vec![layer(0., 4., 0.16, 0.04), layer(3., 16., 0.20, 0.055)],
        }
    }

    pub fn favorite_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: gpui::hsla(0.0, 0.0, 0.0, if self.is_dark() { 0.14 } else { 0.035 }),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(4.0),
            spread_radius: px(0.0),
            inset: false,
        }]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub narrow: bool,
    pub compact_980: bool,
    pub compact_610: bool,
    pub compact_440: bool,
    pub compact_350: bool,
    pub short_755: bool,
    pub short_710: bool,
    pub short_490: bool,
    pub pad: f32,
    pub edge: f32,
    pub bar: f32,
    pub fav_h: f32,
    pub row: f32,
    pub side_size: f32,
    pub rail: f32,
}

impl LayoutMetrics {
    // Center the 32px navigation row at the same height as the 48px top toolbar.
    pub const SIDEBAR_TOOLBAR_TOP: f32 = 8.;

    // Leave a usable strip below Windows' top resize border even with the rail hidden.
    pub fn page_top(&self) -> f32 {
        self.edge.max(16.0)
    }

    pub fn compute(
        width: f32,
        height: f32,
        toolbar_sidebar: bool,
        sidebar_open: bool,
        saved_width: Option<f32>,
    ) -> Self {
        let w = width.max(320.0);
        let h = height.max(320.0);
        let narrow = w < 760.0;
        let compact_980 = w <= 980.0;
        let compact_610 = w <= 610.0;
        let compact_440 = w <= 440.0;
        let compact_350 = w <= 350.0;
        let short_755 = h <= 755.0;
        let short_710 = h <= 710.0;
        let short_490 = h <= 490.0;

        let pad = if compact_980 { 10.0 } else { 13.0 };
        let edge = if compact_980 { 8.0 } else { 10.0 };

        let bar = if toolbar_sidebar {
            0.0
        } else if narrow {
            45.0
        } else if short_710 {
            42.0
        } else if short_755 {
            44.0
        } else {
            48.0
        };

        let fav_h = if short_710 {
            40.0
        } else if short_755 {
            44.0
        } else {
            46.0
        };

        let row = if narrow {
            36.0
        } else {
            let offset = if toolbar_sidebar { 14.0 } else { 10.5 };
            (0.0625 * h - offset).clamp(30.0, 39.0)
        };

        let side_size = if narrow {
            (0.84 * w).min(272.0)
        } else {
            let default_w = if compact_980 {
                228.0
            } else {
                (0.145 * w + 64.0).clamp(244.0, 286.0)
            };
            let max_w = (0.41 * w).min(410.0).max(206.0);
            saved_width.unwrap_or(default_w).clamp(206.0, max_w)
        };

        let rail = if narrow {
            58.0
        } else if sidebar_open {
            side_size
        } else {
            edge
        };

        Self {
            width: w,
            height: h,
            narrow,
            compact_980,
            compact_610,
            compact_440,
            compact_350,
            short_755,
            short_710,
            short_490,
            pad,
            edge,
            bar,
            fav_h,
            row,
            side_size,
            rail,
        }
    }

    pub fn address_width(&self) -> f32 {
        if self.compact_980 {
            (0.26 * self.width).clamp(180.0, 280.0)
        } else {
            (0.23 * self.width).clamp(236.0, 350.0)
        }
    }

    pub fn clamp_sidebar_width(&self, candidate: f32) -> f32 {
        let max_w = (0.41 * self.width).min(410.0).max(206.0);
        candidate.clamp(206.0, max_w)
    }
}
