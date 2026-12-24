use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::*;

/// Convert 0xRRGGBB hex to GPUI Hsla.
pub fn hex(rgb_hex: u32) -> Hsla {
    rgb(rgb_hex).into()
}

/// Convert 0xRRGGBB hex + alpha (0.0..=1.0) to GPUI Hsla.
pub fn hex_alpha(rgb_hex: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(rgb_hex).into();
    c.a = alpha;
    c
}

/// Google Material Design 3 (M3) Violet / Indigo Seed Color System.
/// Provides tonal surface elevation hierarchy and semantic roles for Dark & Light modes.
#[derive(Debug, Clone, Copy)]
pub struct M3Palette {
    // Tonal surface elevation hierarchy
    pub surface_container_lowest: Hsla,
    pub surface: Hsla,
    pub surface_container_low: Hsla,
    pub surface_container: Hsla,
    pub surface_container_high: Hsla,
    pub surface_container_highest: Hsla,

    // On-surface text & icons
    pub on_surface: Hsla,
    pub on_surface_variant: Hsla,

    // Outlines
    pub outline: Hsla,
    pub outline_variant: Hsla,

    // Primary (Violet/Indigo brand)
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    pub on_primary: Hsla,
    pub primary_container: Hsla,
    pub primary_container_hover: Hsla,
    pub on_primary_container: Hsla,

    // Secondary (Muted Lavender)
    pub secondary_container: Hsla,
    pub secondary_container_hover: Hsla,
    pub on_secondary_container: Hsla,

    // Tertiary / Success (Emerald for Run & Build OK)
    pub tertiary: Hsla,
    pub tertiary_hover: Hsla,
    pub on_tertiary: Hsla,
    pub tertiary_container: Hsla,
    pub on_tertiary_container: Hsla,

    // Info (Sky/Cobalt for GDB Debug)
    pub info: Hsla,
    pub info_container: Hsla,
    pub info_container_hover: Hsla,
    pub on_info_container: Hsla,

    // Warning (Amber for Compiler Warnings)
    pub warning: Hsla,
    pub warning_container: Hsla,
    pub on_warning_container: Hsla,

    // Error / Danger (Coral Red for Errors & Stop)
    pub error: Hsla,
    pub error_hover: Hsla,
    pub on_error: Hsla,
    pub error_container: Hsla,
    pub on_error_container: Hsla,
}

impl M3Palette {
    pub fn dark() -> Self {
        Self {
            // Deep obsidian-violet tonal ladder
            surface_container_lowest: hex(0x0E0C15),
            surface: hex(0x14121D),
            surface_container_low: hex(0x1B1826),
            surface_container: hex(0x221E30),
            surface_container_high: hex(0x2B263D),
            surface_container_highest: hex(0x36304C),

            on_surface: hex(0xEAE4F6),
            on_surface_variant: hex(0xAEA5C4),

            outline: hex(0x6D6485),
            outline_variant: hex(0x3D3652),

            // M3 Dark Primary: luminous lavender
            primary: hex(0xCFB8FF),
            primary_hover: hex(0xDECFFF),
            primary_active: hex(0xBA9BFF),
            on_primary: hex(0x2D1066),
            primary_container: hex(0x4A2E8C),
            primary_container_hover: hex(0x5838A3),
            on_primary_container: hex(0xEDE3FF),

            // M3 Dark Secondary Container
            secondary_container: hex(0x3A334D),
            secondary_container_hover: hex(0x473F5E),
            on_secondary_container: hex(0xE6DDF7),

            // M3 Dark Tertiary / Run Emerald
            tertiary: hex(0x5EEAD4),
            tertiary_hover: hex(0x7FF3E0),
            on_tertiary: hex(0x04332C),
            tertiary_container: hex(0x134E4A),
            on_tertiary_container: hex(0xCCFBF1),

            // M3 Dark Info / Debug Cobalt
            info: hex(0x93C5FD),
            info_container: hex(0x1E3A5F),
            info_container_hover: hex(0x274B7A),
            on_info_container: hex(0xDBEAFE),

            // M3 Dark Warning / Amber
            warning: hex(0xFCD34D),
            warning_container: hex(0x4A3208),
            on_warning_container: hex(0xFEF3C7),

            // M3 Dark Error / Coral
            error: hex(0xF2B8B5),
            error_hover: hex(0xF8CFCB),
            on_error: hex(0x601410),
            error_container: hex(0x7C221D),
            on_error_container: hex(0xFFDAD6),
        }
    }

    pub fn light() -> Self {
        Self {
            // Soft alabaster-violet tonal ladder
            surface_container_lowest: hex(0xFFFFFF),
            surface: hex(0xFCF8FF),
            surface_container_low: hex(0xF6F1FC),
            surface_container: hex(0xEFE9F7),
            surface_container_high: hex(0xE8E0F2),
            surface_container_highest: hex(0xDFD5EC),

            on_surface: hex(0x1C1826),
            on_surface_variant: hex(0x544C66),

            outline: hex(0x7C7391),
            outline_variant: hex(0xD2C8E0),

            // M3 Light Primary: Royal Violet
            primary: hex(0x6750A4),
            primary_hover: hex(0x7860B8),
            primary_active: hex(0x563F91),
            on_primary: hex(0xFFFFFF),
            primary_container: hex(0xEADDFF),
            primary_container_hover: hex(0xDEC9FF),
            on_primary_container: hex(0x21005D),

            // M3 Light Secondary Container
            secondary_container: hex(0xE8DEF8),
            secondary_container_hover: hex(0xDDD0F2),
            on_secondary_container: hex(0x1D192B),

            // M3 Light Tertiary / Run Emerald
            tertiary: hex(0x0D9488),
            tertiary_hover: hex(0x0F766E),
            on_tertiary: hex(0xFFFFFF),
            tertiary_container: hex(0xCCFBF1),
            on_tertiary_container: hex(0x042F2E),

            // M3 Light Info / Debug Cobalt
            info: hex(0x2563EB),
            info_container: hex(0xDBEAFE),
            info_container_hover: hex(0xBFDBFE),
            on_info_container: hex(0x1E3A8A),

            // M3 Light Warning / Amber
            warning: hex(0xB45309),
            warning_container: hex(0xFEF3C7),
            on_warning_container: hex(0x78350F),

            // M3 Light Error / Crimson
            error: hex(0xB3261E),
            error_hover: hex(0x9A1F18),
            on_error: hex(0xFFFFFF),
            error_container: hex(0xF9DEDC),
            on_error_container: hex(0x410E0B),
        }
    }

    pub fn for_mode(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Apply our Material Design 3 Violet palette into gpui-kit's global Theme so all built-in
/// components (DockArea, Editor, Input, Scrollbars, Menus) share the exact same visual system.
pub fn apply_m3_theme(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
    Theme::change(mode, window, cx);
    let is_dark = matches!(mode, ThemeMode::Dark);
    let p = M3Palette::for_mode(is_dark);

    Theme::update(cx, |theme| {
        theme.radius = px(12.0);
        theme.radius_lg = px(16.0);

        let c = &mut theme.colors;
        c.background = p.surface_container_lowest;
        c.foreground = p.on_surface;
        c.muted = p.surface_container;
        c.muted_foreground = p.on_surface_variant;
        c.border = p.outline_variant;
        c.input = p.surface_container_high;
        c.ring = p.primary;
        c.caret = p.primary;
        c.selection = hex_alpha(if is_dark { 0x8B5CF6 } else { 0x6750A4 }, 0.30);

        c.sidebar = p.surface_container_low;
        c.sidebar_foreground = p.on_surface;
        c.sidebar_border = p.outline_variant;
        c.sidebar_accent = p.secondary_container;
        c.sidebar_accent_foreground = p.on_secondary_container;
        c.sidebar_primary = p.primary;
        c.sidebar_primary_foreground = p.on_primary;

        c.title_bar = p.surface_container;
        c.tab_bar = p.surface_container_low;

        c.primary = p.primary;
        c.primary_hover = p.primary_hover;
        c.primary_active = p.primary_active;
        c.primary_foreground = p.on_primary;

        c.secondary = p.secondary_container;
        c.secondary_hover = p.secondary_container_hover;
        c.secondary_active = p.surface_container_highest;
        c.secondary_foreground = p.on_secondary_container;

        c.accent = p.primary_container;
        c.accent_foreground = p.on_primary_container;

        c.danger = p.error;
        c.danger_hover = p.error_hover;
        c.danger_active = p.error;
        c.danger_foreground = p.on_error;

        c.success = p.tertiary;
        c.success_hover = p.tertiary_hover;
        c.success_active = p.tertiary;
        c.success_foreground = p.on_tertiary;

        c.warning = p.warning;
        c.warning_hover = p.warning;
        c.warning_active = p.warning;
        c.warning_foreground = p.on_warning_container;

        c.info = p.info;
        c.info_hover = p.info;
        c.info_active = p.info;
        c.info_foreground = p.on_info_container;

        // Button colors
        c.button = p.surface_container_high;
        c.button_hover = p.surface_container_highest;
        c.button_active = p.secondary_container;
        c.button_foreground = p.on_surface;

        c.button_primary = p.primary;
        c.button_primary_hover = p.primary_hover;
        c.button_primary_active = p.primary_active;
        c.button_primary_foreground = p.on_primary;

        c.button_secondary = p.secondary_container;
        c.button_secondary_hover = p.secondary_container_hover;
        c.button_secondary_active = p.surface_container_highest;
        c.button_secondary_foreground = p.on_secondary_container;

        c.button_success = p.tertiary;
        c.button_success_hover = p.tertiary_hover;
        c.button_success_active = p.tertiary;
        c.button_success_foreground = p.on_tertiary;

        c.button_info = p.info_container;
        c.button_info_hover = p.info_container_hover;
        c.button_info_active = p.info_container;
        c.button_info_foreground = p.on_info_container;

        c.button_danger = p.error;
        c.button_danger_hover = p.error_hover;
        c.button_danger_active = p.error;
        c.button_danger_foreground = p.on_error;

        // Popover & List
        c.popover = p.surface_container_high;
        c.popover_foreground = p.on_surface;
        c.list = p.surface_container_low;
        c.list_hover = p.surface_container_high;
        c.list_active = p.primary_container;
        c.list_active_border = p.primary;

        // Scrollbar
        c.scrollbar = p.surface_container_low;
        c.scrollbar_thumb = hex_alpha(if is_dark { 0x9E93BA } else { 0x6750A4 }, 0.35);
        c.scrollbar_thumb_hover = hex_alpha(if is_dark { 0xCFB8FF } else { 0x6750A4 }, 0.60);
    });

    Theme::sync_base(cx);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M3ButtonKind {
    Filled,
    FilledTonal,
    Outlined,
    Text,
    Success,
    Info,
    Danger,
}

/// Build a tactile, pill-shaped Material Design 3 button with unmistakable hover/active states,
/// generous hit target (30px height), pointer cursor, and disabled protection.
pub fn m3_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: M3ButtonKind,
    p: &M3Palette,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, hover_bg, active_bg, fg, border_color) = match kind {
        M3ButtonKind::Filled => (p.primary, p.primary_hover, p.primary_active, p.on_primary, None),
        M3ButtonKind::FilledTonal => (
            p.secondary_container,
            p.secondary_container_hover,
            p.surface_container_highest,
            p.on_secondary_container,
            None,
        ),
        M3ButtonKind::Outlined => (
            gpui_kit::transparent_black(),
            p.surface_container_high,
            p.surface_container_highest,
            p.on_surface,
            Some(p.outline),
        ),
        M3ButtonKind::Text => (
            gpui_kit::transparent_black(),
            p.surface_container_high,
            p.surface_container_highest,
            p.primary,
            None,
        ),
        M3ButtonKind::Success => (
            p.tertiary,
            p.tertiary_hover,
            p.tertiary,
            p.on_tertiary,
            None,
        ),
        M3ButtonKind::Info => (
            p.info_container,
            p.info_container_hover,
            p.info_container,
            p.on_info_container,
            None,
        ),
        M3ButtonKind::Danger => (p.error, p.error_hover, p.error, p.on_error, None),
    };

    let mut el = div()
        .id(id)
        .h(px(30.0))
        .px_3()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .bg(bg)
        .text_color(fg)
        .when_some(border_color, |d, bc| d.border_1().border_color(bc))
        .child(label.into());

    if disabled {
        el = el.opacity(0.42).cursor_default();
    } else {
        el = el
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .active(move |s| s.bg(active_bg))
            .on_click(on_click);
    }

    el
}

/// Compact M3 chip / pill badge (non-interactive or status display).
pub fn m3_badge(
    label: impl Into<SharedString>,
    bg: Hsla,
    fg: Hsla,
) -> Div {
    div()
        .px_2p5()
        .py_0p5()
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(label.into())
}

/// M3 Segmented Button item (used inside a rounded_full container).
pub fn m3_segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &M3Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let bg = if selected {
        p.primary_container
    } else {
        gpui_kit::transparent_black()
    };
    let fg = if selected {
        p.on_primary_container
    } else {
        p.on_surface_variant
    };
    let hover_bg = if selected {
        p.primary_container_hover
    } else {
        p.surface_container_highest
    };

    div()
        .id(id)
        .h(px(26.0))
        .px_2p5()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(label.into())
}

/// M3 Tonal Elevated Card container.
pub fn m3_card(p: &M3Palette) -> Div {
    div()
        .p_3()
        .rounded_xl()
        .bg(p.surface_container)
        .border_1()
        .border_color(p.outline_variant)
        .flex()
        .flex_col()
        .gap_2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn test_m3_palettes_distinct_elevation() {
        let d = M3Palette::dark();
        let l = M3Palette::light();
        assert_ne!(d.surface_container_lowest, d.surface_container);
        assert_ne!(d.surface_container, d.surface_container_high);
        assert_ne!(l.surface_container_lowest, l.surface_container);
        assert_ne!(d.primary, l.primary);
    }
}
