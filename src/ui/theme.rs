//! Semantic UI design tokens and theme definitions for SFXCraft.
//!
//! `AppTheme::Orange` is ported directly from the SFXCraft design system
//! (`sfxcraft.css` / `site.css` `appwin__inner` tokens).
//! `AppTheme::ModernBlue` preserves the original blue desktop palette.

use egui::{Color32, CornerRadius, FontId, Shadow, Stroke, Vec2};
use sfxcraft_core::AppTheme;
use std::collections::BTreeMap;

use super::{FONT_BODY, FONT_SMALL, FONT_TITLE, RADIUS, RADIUS_MD, RADIUS_NONE};

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiTokens {
    // Surfaces
    pub bg_main: Color32,
    pub bg_sidebar: Color32,
    pub bg_menu_bar: Color32,
    pub bg_player: Color32,
    pub bg_surface: Color32,
    pub bg_raised: Color32,
    pub bg_hover: Color32,
    pub bg_pill_active: Color32,
    pub bg_menu: Color32,
    pub bg_menu_hover: Color32,
    pub bg_faint: Color32,
    pub bg_toast: Color32,
    pub bg_widget_inactive: Color32,
    pub bg_widget_hovered: Color32,

    // Tab strip & overlay surfaces
    pub tab_base: Color32,
    pub tab_hover: Color32,
    pub tab_active: Color32,
    pub overlay_hover: Color32,

    // Accent & Selection
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub on_accent_muted: Color32,
    pub focus_ring: Color32,

    // File list & sidebar selection
    pub row_selected_bg: Color32,
    pub row_selected_fg: Color32,
    pub row_hover_bg: Color32,

    // Text
    pub text_bright: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_alert: Color32,

    // Borders
    pub border: Color32,
    pub border_sidebar: Color32,
    pub border_strong: Color32,
    pub grid_line: Color32,

    // Semantic status & stars
    pub star_active: Color32,
    pub danger_bg: Color32,
    /// Alerts strip rows: info uses the accent marker, warning its own colour.
    pub alert_info_bg: Color32,
    pub alert_warning_bg: Color32,
    pub alert_warning_fg: Color32,

    // Waveform & Spectrogram
    pub wave_bg: Color32,
    pub wave_border: Color32,
    pub wave_bar: Color32,
    pub wave_bar_active: Color32,
    pub wave_selection_fill: Color32,
    pub wave_playhead: Color32,
    pub wave_transient: Color32,
    pub wave_zero_line: Color32,
    pub spectrogram_warm: bool,

    // Toggle switch
    pub toggle_off_bg: Color32,
    pub toggle_off_knob: Color32,
    pub toggle_on_knob: Color32,
    pub toggle_border: Option<Color32>,

    // Light search bar (white pill in every theme)
    pub search_surface: Color32,
    pub search_divider: Color32,
    pub search_hint: Color32,
    pub search_text: Color32,
    pub search_text_disabled: Color32,
    pub search_icon: Color32,
    pub search_row_hover: Color32,
    pub search_selection: Color32,

    // Scrims & washes
    pub scrim: Color32,
    pub on_scrim: Color32,
    pub drag_wash: Color32,
    pub view_tint_starred: Color32,

    // Home cards
    pub card_badge: Color32,
    pub card_badge_teal: Color32,
    pub card_badge_slate: Color32,
    pub card_badge_dim: Color32,
    pub card_icon: Color32,
}

impl UiTokens {
    /// SFXCraft Orange theme: ported from the website's `sfxcraft.css` and `appwin__inner`.
    pub const ORANGE: Self = Self {
        // Surfaces (--sfx-bg, --sfx-sunken, --sfx-surface, --sfx-raised, --sfx-hover, --sfx-selected)
        bg_main: Color32::from_rgb(16, 17, 19), // #101113 --sfx-bg
        bg_sidebar: Color32::from_rgb(20, 21, 24), // #141518 --sfx-sunken
        bg_menu_bar: Color32::from_rgb(20, 21, 24), // #141518 --sfx-sunken
        bg_player: Color32::from_rgb(20, 21, 24), // #141518 --sfx-sunken
        bg_surface: Color32::from_rgb(25, 27, 31), // #191b1f --sfx-surface
        bg_raised: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        bg_hover: Color32::from_rgb(43, 46, 52), // #2b2e34 --sfx-hover
        bg_pill_active: Color32::from_rgb(53, 40, 32), // #352820 --sfx-selected
        bg_menu: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        bg_menu_hover: Color32::from_rgb(43, 46, 52), // #2b2e34 --sfx-hover
        bg_faint: Color32::from_rgb(25, 27, 31), // #191b1f --sfx-surface
        bg_toast: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        bg_widget_inactive: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        bg_widget_hovered: Color32::from_rgb(43, 46, 52), // #2b2e34 --sfx-hover

        // Tab strip & overlays
        tab_base: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        tab_hover: Color32::from_rgb(43, 46, 52), // #2b2e34 --sfx-hover
        tab_active: Color32::from_rgb(53, 40, 32), // #352820 --sfx-selected
        overlay_hover: Color32::from_rgb(43, 46, 52), // #2b2e34 --sfx-hover

        // Accent & Selection (--sfx-brand / --sfx-accent / --sfx-on-accent / --sfx-focus)
        accent: Color32::from_rgb(255, 120, 73), // #ff7849 --sfx-brand / --sfx-accent
        accent_hover: Color32::from_rgb(255, 148, 109), // #ff946d --sfx-brand-hover
        accent_pressed: Color32::from_rgb(237, 102, 56), // #ed6638 --sfx-brand-pressed
        accent_soft: Color32::from_rgb(53, 40, 32), // #352820 --sfx-accent-soft
        on_accent: Color32::from_rgb(16, 17, 19), // #101113 --sfx-on-accent
        on_accent_muted: rgba(16, 17, 19, 198),
        focus_ring: Color32::from_rgb(255, 171, 137), // #ffab89 --sfx-focus

        // File list selection (.aw-table .is-sel)
        row_selected_bg: Color32::from_rgb(53, 40, 32), // #352820 --sfx-selected
        row_selected_fg: Color32::from_rgb(242, 243, 245), // #f2f3f5 --sfx-text
        row_hover_bg: Color32::from_rgb(43, 46, 52),    // #2b2e34 --sfx-hover

        // Text (--sfx-text, --sfx-muted, --sfx-subtle, --sfx-danger)
        text_bright: Color32::from_rgb(242, 243, 245), // #f2f3f5 --sfx-text
        text_primary: Color32::from_rgb(242, 243, 245), // #f2f3f5 --sfx-text
        text_secondary: Color32::from_rgb(162, 166, 175), // #a2a6af --sfx-muted
        text_muted: Color32::from_rgb(133, 139, 150),  // #858b96 --sfx-subtle
        text_alert: Color32::from_rgb(255, 133, 137),  // #ff8589 --sfx-danger

        // Borders (--sfx-border, --sfx-border-strong)
        border: Color32::from_rgb(51, 54, 61), // #33363d --sfx-border
        border_sidebar: Color32::from_rgb(51, 54, 61), // #33363d --sfx-border
        border_strong: Color32::from_rgb(101, 107, 118), // #656b76 --sfx-border-strong
        grid_line: rgba(51, 54, 61, 180),

        // Semantic status & stars
        star_active: Color32::from_rgb(244, 198, 110), // #f4c66e --sfx-warning
        danger_bg: Color32::from_rgb(53, 33, 38),      // #352126 --sfx-danger-bg
        alert_info_bg: Color32::from_rgb(36, 39, 45),  // #24272d --sfx-raised
        alert_warning_bg: Color32::from_rgb(52, 44, 30), // #342c1e warning tint
        alert_warning_fg: Color32::from_rgb(244, 198, 110), // #f4c66e --sfx-warning

        // Waveform & Spectrogram (--sfx-sunken, --sfx-wave, --sfx-wave-active, --sfx-wave-selection, --sfx-playhead)
        wave_bg: Color32::from_rgb(20, 21, 24), // #141518 --sfx-sunken
        wave_border: Color32::from_rgb(51, 54, 61), // #33363d --sfx-border
        wave_bar: Color32::from_rgb(162, 166, 175), // #a2a6af --sfx-wave
        wave_bar_active: Color32::from_rgb(255, 120, 73), // #ff7849 --sfx-wave-active
        wave_selection_fill: rgba(255, 120, 73, 46),
        wave_playhead: Color32::from_rgb(242, 243, 245), // #f2f3f5 --sfx-playhead
        wave_transient: rgba(244, 198, 110, 140),
        wave_zero_line: rgba(255, 255, 255, 22),
        spectrogram_warm: true,

        // Toggle switch (.sfx-switch)
        toggle_off_bg: Color32::from_rgb(36, 39, 45), // #24272d --sfx-raised
        toggle_off_knob: Color32::from_rgb(162, 166, 175), // #a2a6af --sfx-muted
        toggle_on_knob: Color32::from_rgb(16, 17, 19), // #101113 --sfx-on-accent
        toggle_border: Some(Color32::from_rgb(101, 107, 118)), // #656b76 --sfx-border-strong

        // Light search bar
        search_surface: Color32::WHITE,
        search_divider: Color32::from_rgb(230, 230, 230),
        search_hint: Color32::from_rgb(153, 153, 153),
        search_text: Color32::from_rgb(51, 51, 51),
        search_text_disabled: Color32::from_rgb(178, 178, 178),
        search_icon: Color32::from_rgb(102, 102, 102),
        search_row_hover: Color32::from_rgb(235, 235, 235),
        search_selection: rgba(255, 120, 73, 90),

        // Scrims & washes
        scrim: Color32::BLACK,
        on_scrim: Color32::WHITE,
        drag_wash: Color32::from_rgba_premultiplied(14, 14, 14, 14),
        view_tint_starred: rgba(40, 110, 72, 65),

        // Home cards
        card_badge: Color32::from_rgb(76, 76, 80),
        card_badge_teal: Color32::from_rgb(56, 94, 108),
        card_badge_slate: Color32::from_rgb(66, 76, 88),
        card_badge_dim: Color32::from_rgb(56, 56, 62),
        card_icon: Color32::from_rgb(230, 230, 234),
    };

    /// Modern Blue theme: preserves the original SFXCraft blue desktop palette.
    pub const MODERN_BLUE: Self = Self {
        bg_main: Color32::from_rgb(24, 24, 24),            // #181818
        bg_sidebar: Color32::from_rgb(16, 16, 16),         // #101010
        bg_menu_bar: Color32::from_rgb(26, 26, 26),        // #1a1a1a
        bg_player: Color32::from_rgb(0, 0, 0),             // #000000
        bg_surface: Color32::from_rgb(32, 32, 32),         // #202020
        bg_raised: Color32::from_rgb(40, 40, 40),          // #282828
        bg_hover: Color32::from_rgb(50, 50, 50),           // #323232
        bg_pill_active: Color32::from_rgb(68, 68, 68),     // #444444
        bg_menu: Color32::from_rgb(25, 25, 25),            // #191919
        bg_menu_hover: Color32::from_rgb(43, 43, 43),      // #2b2b2b
        bg_faint: Color32::from_rgb(29, 29, 29),           // #1d1d1d
        bg_toast: Color32::from_rgb(38, 42, 52),           // #262a34
        bg_widget_inactive: Color32::from_rgb(52, 52, 52), // #343434
        bg_widget_hovered: Color32::from_rgb(61, 61, 61),  // #3d3d3d

        tab_base: Color32::from_rgba_premultiplied(20, 20, 20, 20), // OVERLAY_08
        tab_hover: Color32::from_rgba_premultiplied(31, 31, 31, 31), // OVERLAY_12
        tab_active: Color32::from_rgba_premultiplied(41, 41, 41, 41), // OVERLAY_16
        overlay_hover: Color32::from_rgba_premultiplied(31, 31, 31, 31),

        accent: Color32::from_rgb(0, 114, 255), // #0072ff
        accent_hover: Color32::from_rgb(10, 120, 255),
        accent_pressed: Color32::from_rgb(6, 91, 195),
        accent_soft: Color32::from_rgb(6, 91, 195),
        on_accent: Color32::WHITE,
        on_accent_muted: rgba(255, 255, 255, 217),
        focus_ring: Color32::from_rgb(51, 142, 255),

        row_selected_bg: Color32::from_rgb(6, 89, 195), // #0659c3
        row_selected_fg: Color32::WHITE,
        row_hover_bg: rgba(255, 255, 255, 20),

        text_bright: Color32::WHITE,
        text_primary: Color32::from_rgba_premultiplied(204, 204, 204, 204),
        text_secondary: Color32::from_rgba_premultiplied(153, 153, 153, 153),
        text_muted: Color32::from_rgba_premultiplied(102, 102, 102, 102),
        text_alert: Color32::from_rgba_premultiplied(153, 45, 45, 153),

        border: Color32::from_rgb(70, 70, 70),
        border_sidebar: Color32::from_rgb(30, 30, 32),
        border_strong: Color32::from_rgb(140, 140, 140),
        grid_line: rgba(255, 255, 255, 51),

        star_active: Color32::from_rgb(245, 210, 80),
        danger_bg: Color32::from_rgb(53, 37, 37),
        alert_info_bg: Color32::from_rgb(38, 42, 52), // #262a34
        alert_warning_bg: Color32::from_rgb(56, 48, 28),
        alert_warning_fg: Color32::from_rgb(245, 210, 80),

        wave_bg: Color32::from_rgb(15, 16, 19),
        wave_border: Color32::from_rgb(38, 40, 46),
        wave_bar: Color32::from_rgb(70, 82, 98),
        wave_bar_active: Color32::from_rgb(104, 186, 255),
        wave_selection_fill: rgba(10, 132, 255, 36),
        wave_playhead: Color32::WHITE,
        wave_transient: rgba(255, 195, 65, 130),
        wave_zero_line: rgba(255, 255, 255, 22),
        spectrogram_warm: false,

        toggle_off_bg: Color32::from_rgb(72, 72, 78),
        toggle_off_knob: Color32::WHITE,
        toggle_on_knob: Color32::WHITE,
        toggle_border: None,

        // Light search bar
        search_surface: Color32::WHITE,
        search_divider: Color32::from_rgb(230, 230, 230),
        search_hint: Color32::from_rgb(153, 153, 153),
        search_text: Color32::from_rgb(51, 51, 51),
        search_text_disabled: Color32::from_rgb(178, 178, 178),
        search_icon: Color32::from_rgb(102, 102, 102),
        search_row_hover: Color32::from_rgb(235, 235, 235),
        search_selection: rgba(0, 114, 255, 80),

        // Scrims & washes
        scrim: Color32::BLACK,
        on_scrim: Color32::WHITE,
        drag_wash: Color32::from_rgba_premultiplied(14, 14, 14, 14),
        view_tint_starred: rgba(40, 110, 72, 65),

        // Home cards
        card_badge: Color32::from_rgb(76, 76, 80),
        card_badge_teal: Color32::from_rgb(56, 94, 108),
        card_badge_slate: Color32::from_rgb(66, 76, 88),
        card_badge_dim: Color32::from_rgb(56, 56, 62),
        card_icon: Color32::from_rgb(230, 230, 234),
    };

    pub const fn for_theme(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Orange => Self::ORANGE,
            AppTheme::ModernBlue => Self::MODERN_BLUE,
        }
    }
}

/// Apply egui `Style` / `Visuals` derived from `theme`'s `UiTokens`.
pub fn apply_theme_visuals(ctx: &egui::Context, theme: AppTheme) {
    let t = UiTokens::for_theme(theme);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = t.bg_main;
    style.visuals.window_fill = t.bg_menu;
    style.visuals.menu_corner_radius = CornerRadius::from(if theme == AppTheme::Orange {
        RADIUS_MD
    } else {
        RADIUS_NONE
    });
    style.visuals.window_stroke = if theme == AppTheme::Orange {
        Stroke::new(1.0_f32, t.border)
    } else {
        Stroke::NONE
    };
    style.visuals.popup_shadow = Shadow::NONE;

    let mut text_styles = BTreeMap::new();
    text_styles.insert(egui::TextStyle::Heading, FontId::proportional(FONT_TITLE));
    text_styles.insert(egui::TextStyle::Body, FontId::proportional(FONT_BODY));
    text_styles.insert(egui::TextStyle::Button, FontId::proportional(FONT_BODY));
    text_styles.insert(egui::TextStyle::Small, FontId::proportional(FONT_SMALL));
    text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(FONT_BODY));
    style.text_styles = text_styles;

    style.visuals.extreme_bg_color = t.bg_sidebar;
    style.visuals.faint_bg_color = t.bg_faint;
    style.visuals.selection.bg_fill = t.accent_soft;
    style.visuals.selection.stroke = if theme == AppTheme::Orange {
        Stroke::new(1.0_f32, t.accent)
    } else {
        Stroke::NONE
    };

    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text_primary);
    style.visuals.widgets.noninteractive.bg_fill = t.bg_surface;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border);

    style.visuals.widgets.inactive.bg_fill = t.bg_widget_inactive;
    style.visuals.widgets.inactive.weak_bg_fill = t.bg_widget_inactive;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text_primary);
    style.visuals.widgets.inactive.bg_stroke = if theme == AppTheme::Orange {
        Stroke::new(1.0_f32, t.border)
    } else {
        Stroke::NONE
    };

    style.visuals.widgets.hovered.bg_fill = t.bg_widget_hovered;
    style.visuals.widgets.hovered.weak_bg_fill = t.bg_widget_hovered;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text_bright);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.border_strong);

    style.visuals.widgets.active.bg_fill = t.accent;
    style.visuals.widgets.active.weak_bg_fill = t.accent;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, t.on_accent);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent_hover);

    style.visuals.widgets.open.bg_fill = t.bg_hover;
    style.visuals.widgets.open.weak_bg_fill = t.bg_hover;
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, t.text_bright);
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, t.accent);

    let r = CornerRadius::from(RADIUS);
    style.visuals.widgets.inactive.corner_radius = r;
    style.visuals.widgets.hovered.corner_radius = r;
    style.visuals.widgets.active.corner_radius = r;
    style.visuals.widgets.open.corner_radius = r;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sfxcraft_core::AppSettings;

    #[test]
    fn default_theme_is_orange_from_website_tokens() {
        let settings = AppSettings::default();
        assert_eq!(settings.theme, AppTheme::Orange);
        let t = UiTokens::for_theme(settings.theme);
        assert_eq!(t.accent, Color32::from_rgb(255, 120, 73)); // #ff7849
        assert_eq!(t.bg_main, Color32::from_rgb(16, 17, 19)); // #101113
        assert_eq!(t.row_selected_bg, Color32::from_rgb(53, 40, 32)); // #352820
        assert_eq!(t.on_accent, Color32::from_rgb(16, 17, 19)); // #101113
    }

    #[test]
    fn old_settings_json_without_theme_defaults_to_orange() {
        let parsed: AppSettings = serde_json::from_str("{}").expect("valid empty settings json");
        assert_eq!(parsed.theme, AppTheme::Orange);
    }

    #[test]
    fn modern_blue_theme_roundtrips_and_updates_egui_visuals() {
        let settings = AppSettings {
            theme: AppTheme::ModernBlue,
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).expect("serialize settings");
        let parsed: AppSettings = serde_json::from_str(&json).expect("deserialize settings");
        assert_eq!(parsed.theme, AppTheme::ModernBlue);

        let ctx = egui::Context::default();
        apply_theme_visuals(&ctx, AppTheme::Orange);
        assert_eq!(ctx.style().visuals.panel_fill, UiTokens::ORANGE.bg_main);
        assert_eq!(
            ctx.style().visuals.widgets.active.bg_fill,
            UiTokens::ORANGE.accent
        );

        apply_theme_visuals(&ctx, AppTheme::ModernBlue);
        assert_eq!(
            ctx.style().visuals.panel_fill,
            UiTokens::MODERN_BLUE.bg_main
        );
        assert_eq!(
            ctx.style().visuals.widgets.active.bg_fill,
            UiTokens::MODERN_BLUE.accent
        );
    }
}
