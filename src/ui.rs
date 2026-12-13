use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    Sense, Shape, Stroke, Ui, Vec2,
};
use sfxcraft_audio::{decode_sound_item, platform_audio_backend_name, AudioEngine, ScanCache};
use sfxcraft_core::*;
use sfxcraft_dsp::{export_wav, DecodedAudio, MidiNoteEvent, WaveformData};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

mod alerts;
mod avatars;
mod indexer;
mod shortcuts;
mod tabs_bar;
use tabs_bar::TabAction;
mod theme;

pub use theme::{apply_theme_visuals, UiTokens};

// Tabs bar metrics.
pub const TAB_W: f32 = 142.0; // TAB_WIDTH
pub const TAB_H: f32 = 32.0; // TabButton fixed height, TabsBackground fixed height
pub const TAB_GAP: f32 = 4.0; // tabs row spacing
pub const TAB_PAD_X: f32 = 12.0; // label inset
pub const TAB_ICON_BTN: f32 = 32.0; // square strip buttons (scroll, dropdown, add)
pub const TAB_CLOSE_BTN: f32 = 16.0; // hover remove button
pub const TABS_MAX: usize = 12; // MaxTabs
pub const TABS_STRIP_MAX_W: f32 = 700.0; // TABS_MAX_WIDTH
pub const TABS_DROPDOWN_W: f32 = 180.0; // vertical tab list width
pub const RADIUS_NONE: f32 = 0.0; // square (flat themes)
pub const RADIUS_XS: f32 = 2.0; // waveform bars, badges, handles
pub const RADIUS_SM: f32 = 3.0; // small hover chips, close buttons
pub const RADIUS: f32 = 4.0; // standard radius

// Fixed control sizes (shared so buttons of one kind stay identical)
pub const SIZE_NAV_BTN: Vec2 = Vec2::new(28.0, 26.0); // back/forward in the search row
pub const SIZE_STRIP_BTN: Vec2 = Vec2::new(36.0, 24.0); // waveform info strip / player buttons
pub const SIZE_DIALOG_BTN: Vec2 = Vec2::new(88.0, 28.0); // primary action in popups
pub const SIZE_SEARCH_MODE_BTN: Vec2 = Vec2::new(44.0, 32.0); // search mode button in the bar
pub const SIZE_HOME_CARD: Vec2 = Vec2::new(168.0, 196.0); // home grid card
pub const GAP_CARD_GRID: Vec2 = Vec2::new(16.0, 16.0); // spacing between home cards
pub const RADIUS_MD: f32 = 6.0; // cards, panels, popups
pub const RADIUS_LG: f32 = 12.0; // modals, artwork, hero containers
pub const RADIUS_PILL: f32 = 9.0; // toggle track (18px tall)
pub const MODAL_W: f32 = 360.0; // modal content width
pub const MODAL_BTN_W: f32 = 88.0; // modal action button min width
pub const MODAL_BTN_H: f32 = 30.0; // modal action button height
pub const TOOLTIP_MAX_W: f32 = 360.0; // metadata hover card max content width
pub const TOOLTIP_LABEL_W: f32 = 96.0; // metadata hover card label column min width
pub const GAP_KV_GRID: Vec2 = Vec2::new(16.0, 4.0); // key/value grid spacing (matches shortcuts grid)
pub const GAP_SECTION: f32 = 8.0; // space around a section divider in hover cards
                                  // Player pane geometry.
/// Window heights: at or below `COMPACT_APP_H` the app switches to its compact layout.
pub const MIN_WINDOW_H: f32 = 300.0;
pub const COMPACT_APP_H: f32 = 375.0;
pub const PLAYER_COMPACT_H: f32 = 84.0;
pub const PLAYER_NORMAL_H: f32 = 179.0;
pub const PLAYER_NORMAL_MIN: f32 = 126.0; // drag below this snaps to compact
pub const PLAYER_MAX_H: f32 = 320.0;
pub const PLAYBAR_H: f32 = 52.0;
pub const INFO_STRIP_H: f32 = 24.0;

// Typography scale: egui scales points by pixels_per_point (OS DPI).
/// File list geometry: menu zone 0..18, star zone 18..48.
const FL_MENU_END: f32 = 18.0;
const FL_STAR_START: f32 = 18.0;
const FL_STAR_END: f32 = 48.0;
const FL_ZONE_W: f32 = FL_STAR_END;
const FL_HEADER_H: f32 = 24.0;
/// Header section divider: 1px border token, inset from the header's top and bottom edges.
const FL_HEADER_DIVIDER_INSET: f32 = 5.0;
const FL_HEADER_DIVIDER_W: f32 = 1.0;
/// Column reorder drag: slot marker is accent token, 2px, same inset as the dividers;
/// the dragged header gets a 0.055 white wash.
const FL_DRAG_MARKER_W: f32 = 2.0;
/// Column resize grip hit width and minimum column width (min lives in core).
const FL_RESIZE_GRIP_W: f32 = 8.0;
/// 24x24 icon buttons in the file list top bar (font size cycle).
const FL_TOPBAR_BTN: f32 = 24.0;
/// Segmented choice in Settings (e.g. font size): equal fixed segments, text centred.
const SEG_W: f32 = 72.0;
const SEG_H: f32 = 24.0;
const SEG_GAP: f32 = 4.0;
/// egui centres text on the font line box, which sits ~1px low; nudge for optical centring.
const TEXT_OPTICAL_NUDGE_Y: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowAction {
    ToggleStar,
    Reveal,
    BrowseFolder,
    Remove,
    Rename,
    Shuffle,
}

fn x_end_of(lefts: &[f32], widths: &[f32]) -> f32 {
    lefts.last().zip(widths.last()).map_or(0.0, |(l, w)| l + w)
}

fn file_column_sort(col: FileColumn) -> Option<SortColumn> {
    match col {
        FileColumn::Name => Some(SortColumn::Name),
        FileColumn::Duration => Some(SortColumn::Duration),
        FileColumn::Format => Some(SortColumn::Format),
        FileColumn::Channels => Some(SortColumn::Channels),
        FileColumn::Library => Some(SortColumn::Library),
        FileColumn::Category => Some(SortColumn::Category),
        _ => None,
    }
}

pub const FONT_BODY: f32 = 12.0; // 12px global rule: body, labels, menu items
pub const FONT_H2: f32 = 14.0; // 14px headers, alert rows
/// Alerts strip: row height and the drawn size of the close cross.
pub const ALERT_ROW_H: f32 = 24.0;
pub const ALERT_CLOSE: f32 = 8.0;
pub const FONT_TITLE: f32 = 16.0; // 16px groupbox headings
/// Sidebar panel widths for the minimized mode (include 10px side margins).
const SIDEBAR_MINI_W: f32 = 52.0;
const SIDEBAR_MIN_W: f32 = 200.0;
const SIDEBAR_MAX_W: f32 = 340.0;
const SIDEBAR_DEFAULT_W: f32 = 250.0;
const SIDEBAR_ANIM_SECS: f32 = 0.18;
/// Hit area and drawn thickness of a splitter handle.
const SPLITTER_HIT: f32 = 6.0;
const SPLITTER_LINE: f32 = 2.0;
const SPLITTER_FADE_SECS: f32 = 0.12;
/// Opacity (0-255) of the scrim behind modal dialogs, and its fade time.
const MODAL_DIM_ALPHA: f32 = 0.55;
const MODAL_DIM_FADE_SECS: f32 = 0.15;
pub const FONT_SMALL: f32 = 10.0; // 10px pills, small controls, section labels
pub const FONT_MENU_BAR: f32 = 11.0; // QMenuBar font-size 11px

pub struct SFXCraftApp {
    pub sounds: Vec<SoundItem>,
    pub settings: AppSettings,
    pub starred_ids: HashSet<String>,
    pub removed_ids: HashSet<String>,
    /// Rename dialog: (sound id, text being edited, error).
    pub rename_dialog: Option<(String, String, Option<String>)>,
    pub tab_groups: Vec<TabGroup>,
    pub last_tabs: Vec<SavedTab>,
    pub window_geometry: Option<WindowGeometry>,
    pub restore_prompt: bool,
    pub save_group_dialog: Option<(String, Option<String>)>,
    pub manage_groups_open: bool,
    /// Shuffled result order: (seed, query it was made for).
    pub shuffle_state: Option<(u64, String)>,
    pub collections: Vec<UserCollection>,
    pub curated: Vec<CuratedCollection>,
    pub local_folders: Vec<PathBuf>,
    pub enabled_packs: HashMap<String, bool>,
    pub expanded_packs: HashSet<String>,
    pub search_history: Vec<String>,
    pub search_history_open: bool,
    pub collections_open: bool,
    pub local_library_open: bool,

    pub tabs: Vec<BrowserTab>,
    pub active_tab: usize,
    pub next_tab_id: usize,

    pub sort_col: SortColumn,
    pub sort_asc: bool,
    pub search_history_pos: usize,
    pub exclude_words: String,
    pub exclude_words_draft: String,
    pub match_exactly: String,
    pub match_exactly_draft: String,
    pub advanced_search_open: bool,
    pub settings_filter: String,
    queued_shortcuts: Vec<shortcuts::Action>,
    pub show_waveform_panel: bool,
    /// Player pane: compact mode hides the waveform.
    pub player_compact: bool,
    pub player_normal_h: f32,
    pub player_drag_h: Option<f32>,
    /// Sidebar width when expanded (session only) and whether its edge is being dragged.
    pub sidebar_w: f32,
    pub sidebar_dragging: bool,
    pub show_new_collection_modal: bool,
    pub show_about_modal: bool,
    pub show_shortcuts_modal: bool,
    pub always_on_top: bool,
    pub show_reset_confirm: bool,
    pub new_collection_name: String,
    pub new_collection_color_idx: usize,
    pub status_toast: Option<(String, f64)>,
    /// Alerts strip (session only); dismissed keys stay hidden until restart.
    pub alerts: Vec<alerts::Alert>,
    pub dismissed_alerts: HashSet<String>,

    // Active selection & playback DSP state
    pub selected_sound_id: Option<String>,
    pub active_decoded: Option<DecodedAudio>,
    pub active_waveform: Option<WaveformData>,
    pub sel_start_norm: f32,
    pub sel_end_norm: f32,
    pub drag_anchor_norm: Option<f32>,
    pub pitch_semitones: f32,
    pub gain_db: f32,
    pub reverse_playback: bool,
    pub channel_mode: ChannelMode,
    pub audio: AudioEngine,

    // Background library indexing (see indexer.rs)
    index_cache: ScanCache,
    index_rx: Option<std::sync::mpsc::Receiver<indexer::IndexResult>>,
    index_wanted: bool,
    index_announce: bool,

    // Screenshot automation mode
    pub screenshot_path: Option<PathBuf>,
    /// `--view player*` screenshot scenes: select a sound, optionally compact or menu open.
    pub shot_scene: Option<String>,
    pub frame_count: u32,
    pub screenshot_requested: bool,
    applied_theme: Option<AppTheme>,
    avatar_cache: avatars::AvatarCache,
}

impl SFXCraftApp {
    pub fn new(screenshot_path: Option<PathBuf>, initial_view: Option<String>) -> Self {
        let state_path = Self::state_file_path();
        let persisted: PersistedState = if screenshot_path.is_none() {
            std::fs::read_to_string(&state_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            PersistedState::default()
        };

        // Demo sounds are the empty state; real folders replace them entirely. Folder
        // sounds start from the on-disk index (no disk walk here) and are refreshed by a
        // background scan (`poll_index`).
        let has_folders = !persisted.local_folders.is_empty();
        let index_cache = if has_folders && screenshot_path.is_none() {
            indexer::load_index()
        } else {
            ScanCache::new()
        };
        let sounds = if has_folders {
            indexer::cached_sounds(&index_cache, &persisted.local_folders)
        } else {
            build_demo_library()
        };

        let mut enabled_packs = HashMap::new();
        let mut expanded_packs = HashSet::new();
        for s in &sounds {
            enabled_packs.entry(s.pack_name.clone()).or_insert(true);
        }
        expanded_packs.insert("UI & Interface Essentials".to_string());
        expanded_packs.insert("Combat & Weapon Foley".to_string());

        #[cfg(target_arch = "wasm32")]
        let collections = if persisted.collections.is_empty() {
            default_collections()
        } else {
            persisted.collections
        };
        #[cfg(not(target_arch = "wasm32"))]
        let collections = persisted.collections;
        let collections_open = !collections.is_empty();

        #[cfg(target_arch = "wasm32")]
        let starred_ids = if persisted.starred_ids.is_empty() {
            default_starred_ids()
        } else {
            persisted.starred_ids
        };
        #[cfg(not(target_arch = "wasm32"))]
        let starred_ids = persisted.starred_ids;

        let start_view = match initial_view.as_deref() {
            Some("home") => (ViewKind::Home, "Home".to_string()),
            Some("starred") => (ViewKind::Starred, "Starred".to_string()),
            Some("curated") => (
                ViewKind::CuratedCollectionsGrid,
                "Curated Collections".to_string(),
            ),
            Some("collections") => (ViewKind::MyCollectionsGrid, "My Collections".to_string()),
            Some("settings") | Some("appearance") | Some("appearance-blue") => (
                ViewKind::Settings(SettingsSection::Appearance),
                "Settings".to_string(),
            ),
            Some("settings-playback") => (
                ViewKind::Settings(SettingsSection::Playback),
                "Settings".to_string(),
            ),
            _ => (
                ViewKind::Subfolder {
                    pack: "UI & Interface Essentials".to_string(),
                    subfolder: "Actions".to_string(),
                },
                "Actions".to_string(),
            ),
        };

        let tabs = vec![
            BrowserTab {
                id: 1,
                title: start_view.1,
                view: start_view.0,
                search_query: String::new(),
            },
            BrowserTab {
                id: 2,
                title: "Starred".to_string(),
                view: ViewKind::Starred,
                search_query: String::new(),
            },
        ];

        let mut app = Self {
            sounds,
            settings: persisted.settings,
            starred_ids,
            removed_ids: persisted.removed_ids,
            rename_dialog: None,
            tab_groups: persisted.tab_groups,
            last_tabs: persisted.last_tabs,
            window_geometry: persisted.window,
            restore_prompt: false,
            save_group_dialog: None,
            manage_groups_open: false,
            shuffle_state: None,
            collections,
            #[cfg(target_arch = "wasm32")]
            curated: curated_collections(),
            #[cfg(not(target_arch = "wasm32"))]
            curated: Vec::new(),
            local_folders: persisted.local_folders,
            enabled_packs,
            expanded_packs,
            #[cfg(target_arch = "wasm32")]
            search_history: if persisted.search_history.is_empty() {
                vec![
                    "button".into(),
                    "dagger".into(),
                    "coin".into(),
                    "rain".into(),
                ]
            } else {
                persisted.search_history
            },
            #[cfg(not(target_arch = "wasm32"))]
            search_history: persisted.search_history,
            search_history_open: false,
            collections_open,
            local_library_open: true,
            tabs,
            active_tab: 0,
            next_tab_id: 3,
            sort_col: SortColumn::BestMatch,
            sort_asc: true,
            search_history_pos: 0,
            exclude_words: String::new(),
            exclude_words_draft: String::new(),
            match_exactly: String::new(),
            match_exactly_draft: String::new(),
            advanced_search_open: false,
            settings_filter: String::new(),
            queued_shortcuts: Vec::new(),
            show_waveform_panel: true,
            player_compact: false,
            player_normal_h: PLAYER_NORMAL_H,
            player_drag_h: None,
            sidebar_w: SIDEBAR_DEFAULT_W,
            sidebar_dragging: false,
            show_new_collection_modal: false,
            show_about_modal: false,
            show_shortcuts_modal: false,
            always_on_top: false,
            show_reset_confirm: false,
            new_collection_name: String::new(),
            new_collection_color_idx: 0,
            status_toast: None,
            alerts: Vec::new(),
            dismissed_alerts: HashSet::new(),
            selected_sound_id: None,
            active_decoded: None,
            active_waveform: None,
            sel_start_norm: 0.0,
            sel_end_norm: 1.0,
            drag_anchor_norm: None,
            pitch_semitones: 0.0,
            gain_db: 0.0,
            reverse_playback: false,
            channel_mode: ChannelMode::Stereo,
            audio: AudioEngine::new(),
            index_cache,
            index_rx: None,
            index_wanted: has_folders,
            index_announce: false,
            shot_scene: initial_view.clone().filter(|v| {
                v == "collections"
                    || v == "alerts"
                    || v.starts_with("player")
                    || v.ends_with("-blue")
            }),
            screenshot_path,
            frame_count: 0,
            screenshot_requested: false,
            applied_theme: None,
            avatar_cache: avatars::AvatarCache::default(),
        };

        // Pre-select the first sound (without playing audio in screenshot mode) so the waveform is live immediately
        if let Some(first_id) = app.sounds.first().map(|s| s.id.clone()) {
            app.select_sound(&first_id, false);
        }

        // Reopen last session's tabs per the Settings choice (never in screenshot mode).
        if app.screenshot_path.is_none()
            && !app.last_tabs.is_empty()
            && app.last_tabs != app.saved_tabs()
        {
            match app.settings.restore_tabs {
                RestoreTabsMode::Always => {
                    let tabs = app.last_tabs.clone();
                    app.replace_tabs(&tabs);
                }
                RestoreTabsMode::Ask => app.restore_prompt = true,
                RestoreTabsMode::Never => {}
            }
        }

        app
    }

    fn state_file_path() -> PathBuf {
        let mut p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        p.pop();
        p.push("sfxcraft_state.json");
        p
    }

    /// Window geometry saved at last exit, for building the initial viewport.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_window_geometry() -> Option<WindowGeometry> {
        let json = std::fs::read_to_string(Self::state_file_path()).ok()?;
        serde_json::from_str::<PersistedState>(&json).ok()?.window
    }

    /// Track window size/position; persist when it settles (not mid-drag).
    #[cfg(not(target_arch = "wasm32"))]
    fn track_window_geometry(&mut self, ctx: &egui::Context) {
        if self.screenshot_path.is_some() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let (inner, outer, maximized, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.inner_rect,
                v.outer_rect,
                v.maximized.unwrap_or(false),
                v.minimized.unwrap_or(false),
            )
        });
        let Some(inner) = inner else { return };
        if minimized {
            return;
        }
        let prev = self.window_geometry;
        // While maximized keep the last restored size so un-maximize returns to it.
        let geo = if maximized {
            WindowGeometry {
                maximized: true,
                ..prev.unwrap_or(WindowGeometry {
                    pos: None,
                    size: [inner.width(), inner.height()],
                    maximized: true,
                })
            }
        } else {
            WindowGeometry {
                pos: outer.map(|r| [r.min.x, r.min.y]),
                size: [inner.width(), inner.height()],
                maximized: false,
            }
        };
        if prev != Some(geo) {
            self.window_geometry = Some(geo);
            self.save_state();
        }
    }

    pub fn save_state(&self) {
        if self.screenshot_path.is_some() {
            return;
        }
        let persisted = PersistedState {
            settings: self.settings.clone(),
            starred_ids: self.starred_ids.clone(),
            removed_ids: self.removed_ids.clone(),
            collections: self.collections.clone(),
            local_folders: self.local_folders.clone(),
            search_history: self.search_history.clone(),
            tab_groups: self.tab_groups.clone(),
            last_tabs: self.last_tabs.clone(),
            window: self.window_geometry,
        };
        if let Ok(json) = serde_json::to_string_pretty(&persisted) {
            let _ = std::fs::write(Self::state_file_path(), json);
        }
    }

    /// Screenshot-only scenes for visual checks (`--view player`, `player-compact`,
    /// `player-options`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn apply_shot_scene(&mut self, ctx: &egui::Context) {
        let Some(scene) = self.shot_scene.clone() else {
            return;
        };
        match self.frame_count {
            2 => {
                if scene.ends_with("-blue") {
                    self.settings.theme = AppTheme::ModernBlue;
                }
                if scene == "collections" {
                    // Demo collections so the README screenshot is not an empty grid.
                    let ids: Vec<String> = self.sounds.iter().map(|s| s.id.clone()).collect();
                    let demo: [(&str, [u8; 3], usize); 5] = [
                        ("UI Clicks", [255, 120, 73], 12),
                        ("Tool Sounds", [214, 158, 46], 9),
                        ("Sci-Fi Ambience", [68, 147, 248], 14),
                        ("Pickups & Coins", [86, 196, 120], 7),
                        ("Boss Battle", [190, 80, 120], 11),
                    ];
                    self.collections = demo
                        .iter()
                        .enumerate()
                        .map(|(i, (name, color, n))| UserCollection {
                            id: format!("demo_{}", i + 1),
                            name: name.to_string(),
                            color: *color,
                            sound_ids: ids.iter().cycle().skip(i * 3).take(*n).cloned().collect(),
                        })
                        .collect();
                    self.collections_open = true;
                }
                if scene == "alerts" {
                    self.push_alert(
                        alerts::AlertLevel::Info,
                        "shot-info",
                        "Library synced: 128 sounds from 4 folders",
                    );
                    self.push_alert(
                        alerts::AlertLevel::Warning,
                        "shot-warn",
                        "Library folder not found: D:/Audio/Old SFX Pack (sounds from it are hidden until it is back)",
                    );
                }
                if scene.starts_with("player") {
                    if let Some(id) = self.sounds.first().map(|s| s.id.clone()) {
                        self.select_sound(&id, false);
                    }
                    self.player_compact = scene == "player-compact";
                }
            }
            60 if scene == "player-options" => {
                egui::Popup::open_id(ctx, Id::new("player_options_popup"));
            }
            _ => {}
        }
        ctx.request_repaint();
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.status_toast = Some((msg.into(), now + 3.5));
    }

    pub fn current_tab(&self) -> &BrowserTab {
        &self.tabs[self.active_tab.min(self.tabs.len() - 1)]
    }

    pub fn current_tab_mut(&mut self) -> &mut BrowserTab {
        let idx = self.active_tab.min(self.tabs.len() - 1);
        &mut self.tabs[idx]
    }

    pub fn navigate_current_tab(&mut self, view: ViewKind, title: impl Into<String>) {
        let tab = self.current_tab_mut();
        tab.view = view;
        tab.title = title.into();
    }

    pub fn select_sound(&mut self, sound_id: &str, trigger_autoplay: bool) {
        let Some(item) = self.sounds.iter().find(|s| s.id == sound_id).cloned() else {
            return;
        };
        self.selected_sound_id = Some(item.id.clone());
        if self.settings.reset_pitch_on_new_file {
            self.pitch_semitones = 0.0;
        }
        if self.settings.reset_channel_on_new_file {
            self.channel_mode = ChannelMode::Stereo;
        }
        self.reverse_playback = false;
        self.sel_start_norm = 0.0;
        self.sel_end_norm = 1.0;

        match decode_sound_item(&item) {
            Ok(decoded) => {
                let wf = decoded.build_waveform(320);
                let start = if self.settings.start_from_first_transient {
                    wf.first_transient_norm
                } else {
                    0.0
                };
                self.audio.current_playhead_norm = start;
                self.active_decoded = Some(decoded);
                self.active_waveform = Some(wf);
                if trigger_autoplay && self.settings.autoplay {
                    self.play_active_from(start);
                }
            }
            Err(_) => {
                self.active_decoded = None;
                self.active_waveform = None;
            }
        }
    }

    pub fn play_active_from(&mut self, start_norm: f32) {
        let Some(decoded) = self.active_decoded.clone() else {
            return;
        };
        let s0 = start_norm.clamp(self.sel_start_norm, (self.sel_end_norm - 0.01).max(0.0));
        self.audio.play_processed(
            &decoded,
            s0,
            self.sel_end_norm,
            self.pitch_semitones,
            self.gain_db,
            self.reverse_playback,
            self.channel_mode,
            self.settings.channel_routing,
            self.settings.loop_playback,
        );
    }

    pub fn toggle_play_pause(&mut self) {
        if self.audio.is_playing {
            self.audio.stop();
        } else {
            let start = if self.settings.play_from_last_playhead {
                self.audio.current_playhead_norm
            } else if self.settings.start_from_first_transient && self.sel_start_norm <= 0.001 {
                self.active_waveform
                    .as_ref()
                    .map(|w| w.first_transient_norm)
                    .unwrap_or(0.0)
            } else {
                self.sel_start_norm
            };
            self.play_active_from(start);
        }
    }

    /// Rebuild the library from the configured folders (also the tab Reload action).
    pub fn rescan_local_folders(&mut self, now: f64) {
        if self.local_folders.is_empty() {
            self.sounds = build_demo_library();
            for s in &self.sounds {
                self.enabled_packs
                    .entry(s.pack_name.clone())
                    .or_insert(true);
            }
            self.set_toast(format!("Library synced: {} sounds", self.sounds.len()), now);
        } else {
            // Scan runs in the background; the toast fires when it lands.
            self.request_index(true);
        }
    }

    /// Drop a configured root, forget its cached files, and fall back to the demo
    /// library when it was the last one.
    pub fn remove_local_folder(&mut self, idx: usize, now: f64) {
        if idx >= self.local_folders.len() {
            return;
        }
        let removed = self.local_folders.remove(idx);
        let remaining = self.local_folders.clone();
        let covered = |p: &std::path::Path| remaining.iter().any(|f| p.starts_with(f));
        self.index_cache.retain(|path, _| covered(path));
        self.sounds
            .retain(|s| s.file_path.as_deref().map_or(!s.is_local_disk, covered));
        if let Some(name) = removed.file_name().and_then(|n| n.to_str()) {
            self.expanded_packs.remove(name);
        }
        if self.local_folders.is_empty() {
            self.sounds = build_demo_library();
            for s in &self.sounds {
                self.enabled_packs
                    .entry(s.pack_name.clone())
                    .or_insert(true);
            }
        } else {
            self.request_index(false);
        }
        self.save_state();
        self.set_toast(format!("Removed folder {}", removed.display()), now);
    }

    pub fn add_local_folder_dialog(&mut self, now: f64) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Add Local Sound Library Folder")
            .pick_folder()
        {
            if !self.local_folders.contains(&folder) {
                if let Some(pack_name) = folder.file_name().and_then(|s| s.to_str()) {
                    self.expanded_packs.insert(pack_name.to_string());
                }
                self.local_folders.push(folder);
                self.local_library_open = true;
                // First real folder: drop the demo pack from the live list.
                if self.local_folders.len() == 1 {
                    self.sounds.retain(|s| s.is_local_disk);
                }
                self.save_state();
                self.request_index(true);
                self.set_toast("Folder added, indexing in the background", now);
            } else {
                self.set_toast("That folder is already in your library", now);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = now;
            self.push_alert(
                alerts::AlertLevel::Info,
                "web-local-folders",
                "Local folder scanning is available on desktop builds",
            );
        }
    }

    pub fn trigger_midi_note(&mut self, note: u8, velocity: u8) {
        let ev = MidiNoteEvent {
            channel: 0,
            note,
            velocity,
        };
        self.pitch_semitones = ev.semitone_offset_from_c4().clamp(-24.0, 24.0);
        self.gain_db = ev.velocity_gain_db().clamp(-24.0, 12.0);
        self.play_active_from(self.sel_start_norm);
    }

    pub fn export_active_sound(&mut self, now: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            self.set_toast("WAV file export is available on desktop builds", now);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(sound_id) = self.selected_sound_id.clone() else {
                return;
            };
            let Some(item) = self.sounds.iter().find(|s| s.id == sound_id).cloned() else {
                return;
            };
            let Some(decoded) = self.active_decoded.clone() else {
                return;
            };

            let mut base = if self.settings.force_ucs_naming {
                format!("{}_{}", item.ucs_code, item.name)
            } else {
                item.name.clone()
            };
            if self.settings.export_prefix_enabled && !self.settings.export_prefix.is_empty() {
                base = format!("{}{}", self.settings.export_prefix, base);
            }
            if self.settings.export_suffix_enabled && !self.settings.export_suffix.is_empty() {
                base = format!("{}{}", base, self.settings.export_suffix);
            }
            if self.settings.export_replace_spaces {
                base = base
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
            }
            if base.len() > self.settings.export_max_len {
                base.truncate(self.settings.export_max_len);
            }
            let suggested = format!("{}.wav", base);

            if let Some(path) = rfd::FileDialog::new()
                .set_title("Export Processed Sound (WAV)")
                .set_file_name(&suggested)
                .add_filter("WAV Audio", &["wav"])
                .save_file()
            {
                let norm_target = match self.settings.export_gain_mode {
                    ExportGainMode::Off => None,
                    ExportGainMode::NormalizeMinus1dB => Some(-1.0),
                    ExportGainMode::Normalize0dB => Some(0.0),
                    ExportGainMode::ApplyPlayerGain => None,
                };
                let gain = match self.settings.export_gain_mode {
                    ExportGainMode::ApplyPlayerGain => self.gain_db,
                    _ => 0.0,
                };
                let processed = decoded.process_region(
                    self.sel_start_norm,
                    self.sel_end_norm,
                    self.pitch_semitones,
                    gain,
                    self.reverse_playback,
                    self.channel_mode,
                    ChannelRouting::default(),
                    norm_target,
                );
                match export_wav(&processed, &path) {
                    Ok(()) => self.set_toast(format!("Exported {}", path.display()), now),
                    Err(e) => self.push_alert(
                        alerts::AlertLevel::Warning,
                        format!("export:{}", path.display()),
                        format!("Export failed for {}: {e}", path.display()),
                    ),
                }
            }
        }
    }

    pub fn filtered_sounds(&self) -> Vec<usize> {
        let tab = self.current_tab();
        let q = tab.search_query.trim().to_ascii_lowercase();
        let terms: Vec<&str> = q.split_whitespace().collect();
        let excludes = split_comma_list(&self.exclude_words);
        let exact_matches = split_comma_list(&self.match_exactly);

        let mut indices: Vec<usize> = self
            .sounds
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if self.removed_ids.contains(&s.id) {
                    return false;
                }
                let view_ok = match &tab.view {
                    ViewKind::AllLocal => *self.enabled_packs.get(&s.pack_name).unwrap_or(&true),
                    ViewKind::Pack(p) => s.pack_name == *p,
                    ViewKind::Subfolder { pack, subfolder } => {
                        s.pack_name == *pack && s.subfolder == *subfolder
                    }
                    ViewKind::Starred => self.starred_ids.contains(&s.id),
                    ViewKind::UserCollection(cid) => self
                        .collections
                        .iter()
                        .find(|c| c.id == *cid)
                        .map(|c| c.sound_ids.contains(&s.id))
                        .unwrap_or(false),
                    ViewKind::CuratedCollection(cid) => self
                        .curated
                        .iter()
                        .find(|c| c.id == cid.as_str())
                        .map(|c| {
                            let hay = format!(
                                "{} {} {} {}",
                                s.name, s.description, s.category, s.library_path
                            )
                            .to_ascii_lowercase();
                            c.keywords.iter().any(|kw| hay.contains(kw))
                        })
                        .unwrap_or(false),
                    _ => true,
                };
                if !view_ok {
                    return false;
                }
                if terms.is_empty() && excludes.is_empty() && exact_matches.is_empty() {
                    return true;
                }
                // Search-in scope from the advanced search popup.
                let hay = build_search_hay(s, self.settings.search_in);
                let terms_ok = terms.is_empty()
                    || terms.iter().all(|t| {
                        if let Some(neg) = t.strip_prefix('-') {
                            !neg.is_empty() && !hay.contains(neg)
                        } else {
                            hay.contains(t)
                        }
                    });
                // Exclude words reject any item containing one of them.
                let excl_ok = excludes.iter().all(|w| !hay.contains(w.as_str()));
                // Match exactly requires whole-word presence of every phrase.
                let match_ok = exact_matches.iter().all(|m| whole_word_contains(&hay, m));
                terms_ok && excl_ok && match_ok
            })
            .map(|(i, _)| i)
            .collect();

        // Best match keeps the search order; explicit columns sort the list.
        if self.sort_col != SortColumn::BestMatch {
            indices.sort_by(|&a, &b| {
                let sa = &self.sounds[a];
                let sb = &self.sounds[b];
                let ord = match self.sort_col {
                    SortColumn::Name => sa.name.to_lowercase().cmp(&sb.name.to_lowercase()),
                    SortColumn::Duration => sa
                        .duration_secs
                        .partial_cmp(&sb.duration_secs)
                        .unwrap_or(std::cmp::Ordering::Equal),
                    SortColumn::Format => sa.format_label().cmp(&sb.format_label()),
                    SortColumn::Channels => sa.channels.cmp(&sb.channels),
                    SortColumn::Library => sa.library_path.cmp(&sb.library_path),
                    SortColumn::Category => sa.category.cmp(&sb.category),
                    SortColumn::SampleRate => sa.sample_rate.cmp(&sb.sample_rate),
                    SortColumn::BitRate => sa.bit_depth.cmp(&sb.bit_depth),
                    SortColumn::BestMatch => std::cmp::Ordering::Equal,
                };
                if self.sort_asc {
                    ord
                } else {
                    ord.reverse()
                }
            });
        }

        if let Some((seed, for_query)) = &self.shuffle_state {
            if *for_query == q && self.sort_col == SortColumn::BestMatch {
                use std::hash::{Hash, Hasher};
                indices.sort_by_cached_key(|&i| {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    seed.hash(&mut h);
                    self.sounds[i].id.hash(&mut h);
                    h.finish()
                });
            }
        }

        indices
    }

    pub fn pack_tree(&self) -> BTreeMap<String, Vec<String>> {
        let mut tree: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for s in &self.sounds {
            let entry = tree.entry(s.pack_name.clone()).or_default();
            if !entry.contains(&s.subfolder) {
                entry.push(s.subfolder.clone());
            }
        }
        for subs in tree.values_mut() {
            subs.sort();
        }
        tree
    }

    /// Folder on disk behind a sidebar pack (or one of its subfolders).
    fn sidebar_dir(&self, pack: &str, sub: Option<&str>) -> Option<PathBuf> {
        match sub {
            None => self
                .local_folders
                .iter()
                .find(|f| f.file_name().and_then(|n| n.to_str()) == Some(pack))
                .cloned(),
            Some(sub) => self
                .sounds
                .iter()
                .find(|s| s.pack_name == pack && s.subfolder == sub)
                .and_then(|s| s.file_path.as_ref())
                .and_then(|p| p.parent().map(|d| d.to_path_buf())),
        }
    }

    fn delete_collection(&mut self, id: &str, now: f64) {
        self.collections.retain(|c| c.id != id);
        for tab in self.tabs.iter_mut() {
            if tab.view == ViewKind::UserCollection(id.to_string()) {
                tab.view = ViewKind::MyCollectionsGrid;
                tab.title = "My Collections".to_string();
            }
        }
        self.save_state();
        self.set_toast("Collection deleted", now);
    }

    pub fn tokens(&self) -> UiTokens {
        UiTokens::for_theme(self.settings.theme)
    }

    // QMenu::item contract: transparent rest background, theme hover, square corners.
    fn menu_item_visuals(ui: &mut Ui, t: &UiTokens) {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        v.widgets.hovered.bg_fill = t.bg_menu_hover;
        v.widgets.active.bg_fill = t.bg_menu_hover;
        // egui draws a 1px outline on inactive buttons; QMenu items have none.
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.bg_stroke = Stroke::NONE;
        v.widgets.inactive.corner_radius = CornerRadius::from(RADIUS_NONE);
        v.widgets.hovered.corner_radius = CornerRadius::from(RADIUS_NONE);
        v.widgets.active.corner_radius = CornerRadius::from(RADIUS_NONE);
    }

    /// Flips `value` on click and marks the response changed (see `menu_toggle`).
    fn menu_checkbox(ui: &mut Ui, value: &mut bool, label: &str) -> egui::Response {
        let mut resp = Self::menu_toggle(ui, label, "", *value);
        if resp.clicked() {
            *value = !*value;
            resp.mark_changed();
        }
        resp
    }

    pub fn configure_visuals(ctx: &egui::Context) {
        // Load Segoe UI app-wide on Windows; wasm keeps egui defaults.
        if let Ok(segoe) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "segoe_ui".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(segoe)),
            );
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .expect("Proportional family always exists")
                .insert(0, "segoe_ui".to_owned());
            ctx.set_fonts(fonts);
        }
        apply_theme_visuals(ctx, AppTheme::default());
    }

    pub fn ui_frame(&mut self, ctx: &egui::Context) {
        if self.applied_theme != Some(self.settings.theme) {
            apply_theme_visuals(ctx, self.settings.theme);
            self.applied_theme = Some(self.settings.theme);
        }
        let t = self.tokens();
        let now = ctx.input(|i| i.time);
        self.poll_index(ctx, now);
        self.track_open_tabs();

        // Audio playback tick + autoplay next
        let finished = self.audio.tick();
        if self.audio.is_playing {
            ctx.request_repaint();
        }
        if finished && self.settings.autoplay_next_file {
            self.step_selection(1);
        }

        // Global keyboard shortcuts: see ui/shortcuts.rs.
        self.handle_shortcuts(ctx, now);

        #[cfg(not(target_arch = "wasm32"))]
        self.track_window_geometry(ctx);

        // Mouse Back/Forward buttons traverse search history.
        let (mouse_back, mouse_fwd) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Extra1),
                i.pointer.button_pressed(egui::PointerButton::Extra2),
            )
        });
        if mouse_back {
            self.history_step(true);
        } else if mouse_fwd {
            self.history_step(false);
        }

        // Compact app mode: short windows get the rail sidebar and the compact player so the
        // results table keeps the room. Derived each frame; saved settings are untouched.
        let compact_app = ctx.screen_rect().height() <= COMPACT_APP_H;

        // 1. Top Menu Bar
        egui::TopBottomPanel::top("menu_bar")
            .exact_height(26.0)
            .frame(
                Frame::new()
                    .fill(t.bg_menu_bar)
                    .inner_margin(Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                self.render_menu_bar(ui, now);
            });

        // 2. Top Search & Browser Tabs Bar
        egui::TopBottomPanel::top("search_tab_bar")
            .exact_height(42.0)
            .frame(
                Frame::new()
                    .fill(t.bg_main)
                    .inner_margin(Margin::symmetric(10, 6))
                    .stroke(Stroke::new(1.0_f32, t.border)),
            )
            .show(ctx, |ui| {
                self.render_search_and_tabs(ui, now);
            });

        // 2b. Alerts strip (only while there are alerts)
        self.render_alerts_strip(ctx);

        // 3. Bottom Waveform & Audio Player Panel
        if self.show_waveform_panel && self.selected_sound_id.is_some() {
            let target_h = if self.player_compact || compact_app {
                PLAYER_COMPACT_H
            } else {
                self.player_normal_h
            };
            let shown_h = match self.player_drag_h {
                Some(h) => h,
                None => ctx.animate_value_with_time(Id::new("player_h"), target_h, 0.2),
            };
            egui::TopBottomPanel::bottom("waveform_player")
                .resizable(false)
                .exact_height(shown_h)
                .frame(
                    Frame::new()
                        .fill(t.bg_player)
                        .inner_margin(Margin::symmetric(0, 0))
                        .stroke(Stroke::new(1.0_f32, t.border)),
                )
                .show(ctx, |ui| {
                    self.render_player_resize_grip(ui);
                    self.render_waveform_player(ui, now);
                });
        }

        // 4. Left Sidebar (width depends on SidebarMode)
        let in_settings = matches!(self.current_tab().view, ViewKind::Settings(_));
        // A saved NavOnly (mode is parked) falls back to the full sidebar.
        if self.settings.sidebar_mode == SidebarMode::NavOnly && !SidebarMode::NAV_ONLY_ENABLED {
            self.settings.sidebar_mode = SidebarMode::Main;
        }
        let mode = if compact_app {
            SidebarMode::Minimized
        } else {
            self.settings.sidebar_mode
        };
        // Width is always driven by us: it eases between the rail and the user's width, and
        // snaps while the edge is being dragged.
        let target_w = if mode == SidebarMode::Minimized {
            SIDEBAR_MINI_W
        } else {
            self.sidebar_w
        };
        let anim_time = if self.sidebar_dragging {
            0.0
        } else {
            SIDEBAR_ANIM_SECS
        };
        let shown_w = ctx.animate_value_with_time(Id::new("sidebar_w"), target_w, anim_time);
        // While the width eases, only the mode button is drawn: relaying rows out at
        // in-between widths (and swapping layouts) is what made the sidebar flicker.
        let animating = (shown_w - target_w).abs() > 0.5;
        egui::SidePanel::left("left_sidebar")
            .frame(
                Frame::new()
                    .fill(t.bg_sidebar)
                    .inner_margin(Margin::symmetric(10, 8))
                    .stroke(Stroke::new(1.0_f32, t.border_sidebar)),
            )
            .resizable(false)
            .exact_width(shown_w)
            .show(ctx, |ui| {
                if mode != SidebarMode::Minimized {
                    self.render_sidebar_grip(ui, &t);
                }
                if in_settings {
                    self.render_settings_sidebar(ui);
                    return;
                }
                self.render_sidebar_mode_toggle(ui, &t);
                if animating {
                    return;
                }
                match mode {
                    SidebarMode::Main => self.render_main_sidebar(ui, now),
                    _ => self.render_nav_sidebar(ui, mode == SidebarMode::Minimized),
                }
            });

        // 5. Main Central Workspace
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg_main))
            .show(ctx, |ui| {
                // Subtle tinted backdrop for Starred (forest green) or UserCollection (collection color)
                self.paint_view_tint(ui);

                let view = self.current_tab().view.clone();
                Frame::new()
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| match view {
                        ViewKind::Home => self.render_home_view(ui, now),
                        ViewKind::CuratedCollectionsGrid => self.render_curated_grid(ui),
                        ViewKind::MyCollectionsGrid => self.render_my_collections_grid(ui),
                        ViewKind::Settings(section) => self.render_settings_view(ui, section, now),
                        _ => self.render_sound_table_view(ui, now),
                    });
            });

        // New Collection Modal
        if self.show_new_collection_modal {
            self.render_new_collection_modal(ctx, now);
        }

        if self.show_about_modal {
            self.render_about_modal(ctx, now);
        }
        if self.show_shortcuts_modal {
            self.render_shortcuts_modal(ctx);
        }
        if self.show_reset_confirm {
            self.render_reset_confirm(ctx, now);
        }

        let any_modal = self.show_new_collection_modal
            || self.show_about_modal
            || self.show_shortcuts_modal
            || self.show_reset_confirm
            || self.rename_dialog.is_some()
            || self.restore_prompt
            || self.save_group_dialog.is_some()
            || self.manage_groups_open;
        paint_modal_dim(ctx, &t, any_modal);

        self.render_index_indicator(ctx);
        self.render_rename_dialog(ctx, now);
        self.render_tab_group_dialogs(ctx, now);

        // Status Toast Overlay
        if let Some((msg, until)) = &self.status_toast {
            if now < *until {
                egui::Area::new(Id::new("toast_area"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -170.0))
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(t.bg_toast)
                            .corner_radius(CornerRadius::from(RADIUS_MD))
                            .stroke(Stroke::new(1.0_f32, t.accent))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(msg).color(t.text_bright).size(FONT_H2),
                                    )
                                    .extend(),
                                );
                            });
                    });
            } else {
                self.status_toast = None;
            }
        }
    }

    fn step_selection(&mut self, delta: i32) {
        let filtered = self.filtered_sounds();
        if filtered.is_empty() {
            return;
        }
        let cur_pos = self
            .selected_sound_id
            .as_ref()
            .and_then(|id| filtered.iter().position(|&idx| self.sounds[idx].id == *id));
        let next_pos = match cur_pos {
            Some(p) => (p as i32 + delta).clamp(0, filtered.len() as i32 - 1) as usize,
            None => 0,
        };
        let next_id = self.sounds[filtered[next_pos]].id.clone();
        self.select_sound(&next_id, true);
    }

    fn paint_view_tint(&self, ui: &Ui) {
        let tint: Option<Color32> = match &self.current_tab().view {
            ViewKind::Starred => Some(self.tokens().view_tint_starred),
            ViewKind::UserCollection(cid) => {
                self.collections.iter().find(|c| c.id == *cid).map(|c| {
                    Color32::from_rgba_unmultiplied(c.color[0], c.color[1], c.color[2], 58)
                })
            }
            ViewKind::CuratedCollection(cid) => {
                self.curated.iter().find(|c| c.id == cid.as_str()).map(|c| {
                    Color32::from_rgba_unmultiplied(c.color_a[0], c.color_a[1], c.color_a[2], 58)
                })
            }
            _ => None,
        };
        if let Some(c) = tint {
            let rect = ui.max_rect();
            let mut mesh = egui::Mesh::default();
            let top_col = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), c.a());
            let bot_col = Color32::TRANSPARENT;
            let fade_bottom = rect.top() + (rect.height() * 0.65).min(360.0);
            mesh.colored_vertex(Pos2::new(rect.left(), rect.top()), top_col);
            mesh.colored_vertex(Pos2::new(rect.right(), rect.top()), top_col);
            mesh.colored_vertex(Pos2::new(rect.right(), fade_bottom), bot_col);
            mesh.colored_vertex(Pos2::new(rect.left(), fade_bottom), bot_col);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(Shape::mesh(mesh));
        }
    }

    fn render_menu_bar(&mut self, ui: &mut Ui, now: f64) {
        let t = self.tokens();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
            ui.menu_button(
                RichText::new("File")
                    .size(FONT_MENU_BAR)
                    .color(t.text_primary),
                |ui| {
                    Self::menu_item_visuals(ui, &t);
                    if ui.button("Add Local Folder...").clicked() {
                        ui.close();
                        self.add_local_folder_dialog(now);
                    }
                    if ui.button("Export Selected Sound (WAV)...").clicked() {
                        ui.close();
                        self.export_active_sound(now);
                    }
                    ui.separator();
                    if ui.button("New Collection...").clicked() {
                        ui.close();
                        self.show_new_collection_modal = true;
                    }
                    if ui.button("Settings").clicked() {
                        ui.close();
                        self.navigate_current_tab(
                            ViewKind::Settings(SettingsSection::Appearance),
                            "Settings",
                        );
                    }
                },
            );
            ui.menu_button(
                RichText::new("Edit")
                    .size(FONT_MENU_BAR)
                    .color(t.text_primary),
                |ui| {
                    Self::menu_item_visuals(ui, &t);
                    // Destructive sample edits arrive with the waveform editor (#16);
                    // shown disabled until implemented.
                    for (label, key) in [
                        ("Reverse", "Ctrl+R"),
                        ("Swap Stereo Channels", "Ctrl+I"),
                        ("Normalize", "Ctrl+N"),
                        ("MS Decode", "Ctrl+D"),
                        ("To Stereo", "J"),
                    ] {
                        Self::menu_row(ui, label, key, false);
                    }
                    ui.add_enabled_ui(false, |ui| {
                        menu_submenu(ui, "To Mono", |_| {});
                    });
                    ui.separator();
                    if ui.button("Toggle Star on Selected (S)").clicked() {
                        ui.close();
                        if let Some(id) = self.selected_sound_id.clone() {
                            if !self.starred_ids.remove(&id) {
                                self.starred_ids.insert(id);
                            }
                            self.save_state();
                        }
                    }
                    if ui.button("Reset Pitch & Gain").clicked() {
                        ui.close();
                        self.pitch_semitones = 0.0;
                        self.gain_db = 0.0;
                        self.reverse_playback = false;
                    }
                    if ui.button("Reset Trim Selection").clicked() {
                        ui.close();
                        self.sel_start_norm = 0.0;
                        self.sel_end_norm = 1.0;
                    }
                },
            );
            ui.menu_button(
                RichText::new("Database")
                    .size(FONT_MENU_BAR)
                    .color(t.text_primary),
                |ui| {
                    Self::menu_item_visuals(ui, &t);
                    if ui.button("Rescan Local Folders").clicked() {
                        ui.close();
                        self.rescan_local_folders(now);
                    }
                    if ui.button("Column Settings...").clicked() {
                        ui.close();
                        self.navigate_current_tab(
                            ViewKind::Settings(SettingsSection::Columns),
                            "Settings",
                        );
                    }
                    if ui.button("UCS Categories...").clicked() {
                        ui.close();
                        self.navigate_current_tab(
                            ViewKind::Settings(SettingsSection::Ucs),
                            "Settings",
                        );
                    }
                },
            );
            ui.menu_button(
                RichText::new("Window")
                    .size(FONT_MENU_BAR)
                    .color(t.text_primary),
                |ui| {
                    Self::menu_item_visuals(ui, &t);
                    if Self::menu_row(ui, "Sounds", "", true) {
                        ui.close();
                        self.navigate_current_tab(ViewKind::Home, "Home");
                    }
                    if Self::menu_checkbox(
                        ui,
                        &mut self.show_waveform_panel,
                        "Show Waveform Player",
                    )
                    .clicked()
                    {
                        ui.close();
                    }
                    ui.separator();
                    menu_submenu(ui, "Tabs", |ui| {
                        Self::menu_item_visuals(ui, &t);
                        let n = self.tabs.len();
                        let active = self.active_tab.min(n - 1);
                        if Self::menu_row(ui, "New Tab", "Ctrl+T", !self.tab_limit_reached()) {
                            ui.close();
                            self.apply_tab_action(TabAction::AddRight(n - 1), now);
                        }
                        if Self::menu_row(ui, "Close Tab", "Ctrl+W", true) {
                            ui.close();
                            self.apply_tab_action(TabAction::Close(active), now);
                        }
                        if Self::menu_row(ui, "Next Tab", "Ctrl+Tab", n > 1) {
                            ui.close();
                            self.active_tab = (active + 1) % n;
                        }
                        if Self::menu_row(ui, "Previous Tab", "Ctrl+Shift+Tab", n > 1) {
                            ui.close();
                            self.active_tab = (active + n - 1) % n;
                        }
                        ui.separator();
                        for k in 0..n.min(9) {
                            let label = format!("{}  {}", k + 1, self.tabs[k].title);
                            if Self::menu_row(ui, &label, &format!("Ctrl+{}", k + 1), true) {
                                ui.close();
                                self.active_tab = k;
                            }
                        }
                    });
                    ui.separator();
                    menu_submenu(ui, "Appearance", |ui| {
                        Self::menu_item_visuals(ui, &t);
                        for theme in AppTheme::ALL {
                            let on = self.settings.theme == theme;
                            let label = if on {
                                format!("{} | Active", theme.label())
                            } else {
                                theme.label().to_string()
                            };
                            if Self::menu_row(ui, &label, "", true) {
                                ui.close();
                                self.settings.theme = theme;
                                self.save_state();
                            }
                        }
                        ui.separator();
                        if Self::menu_row(ui, "Customize...", "", true) {
                            ui.close();
                            self.navigate_current_tab(
                                ViewKind::Settings(SettingsSection::Appearance),
                                "Settings",
                            );
                        }
                    });
                    ui.separator();
                    if Self::menu_row(ui, "Universal Category System Browser", "", true) {
                        ui.close();
                        self.navigate_current_tab(
                            ViewKind::Settings(SettingsSection::Ucs),
                            "Settings",
                        );
                    }
                    ui.separator();
                    if Self::menu_toggle(ui, "Always on Top", "Ctrl+Shift+T", self.always_on_top)
                        .clicked()
                    {
                        ui.close();
                        self.toggle_always_on_top(ui.ctx());
                    }
                },
            );
            ui.menu_button(
                RichText::new("Help")
                    .size(FONT_MENU_BAR)
                    .color(t.text_primary),
                |ui| {
                    Self::menu_item_visuals(ui, &t);
                    if Self::menu_row(ui, "Support & Contact", "", true) {
                        ui.close();
                        ui.ctx().open_url(egui::OpenUrl::new_tab(SUPPORT_URL));
                    }
                    if Self::menu_row(ui, "Keyboard Shortcuts", "", true) {
                        ui.close();
                        self.show_shortcuts_modal = true;
                    }
                    ui.separator();
                    if Self::menu_row(ui, "Report a Problem", "", true) {
                        ui.close();
                        ui.ctx().open_url(egui::OpenUrl::new_tab(ISSUES_URL));
                    }
                    if Self::menu_row(ui, "Copy Diagnostics", "", true) {
                        ui.close();
                        ui.ctx().copy_text(diagnostics_text());
                        self.set_toast("Diagnostics copied".to_string(), now);
                    }
                    ui.separator();
                    if Self::menu_row(ui, "License Agreement", "", true) {
                        ui.close();
                        ui.ctx().open_url(egui::OpenUrl::new_tab(LICENSE_URL));
                    }
                    if Self::menu_row(ui, "About SFXCraft", "", true) {
                        ui.close();
                        self.show_about_modal = true;
                    }
                },
            );
        });
    }

    /// Full-width menu row with an optional right-aligned shortcut hint.
    fn menu_row(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
        let btn = egui::Button::new(label)
            .shortcut_text(shortcut)
            .min_size(Vec2::new(ui.available_width(), 22.0));
        ui.add_enabled(enabled, btn).clicked()
    }

    /// Toggle row: state is spelled out as "Label | On" / "Label | Off" so labels stay
    /// flush left with every other row (no tick gutter).
    fn menu_toggle(ui: &mut Ui, label: &str, shortcut: &str, on: bool) -> egui::Response {
        let state = if on { "On" } else { "Off" };
        let btn = egui::Button::new(format!("{label} | {state}"))
            .shortcut_text(shortcut)
            .min_size(Vec2::new(ui.available_width(), 22.0));
        ui.add(btn)
    }

    fn toggle_always_on_top(&mut self, ctx: &egui::Context) {
        self.always_on_top = !self.always_on_top;
        let level = if self.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn render_reset_confirm(&mut self, ctx: &egui::Context, now: f64) {
        let t = self.tokens();
        let mut open = true;
        modal_window("Reset Settings")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(MODAL_W);
                ui.label(
                    RichText::new("Reset all settings to their defaults?")
                        .size(FONT_BODY)
                        .color(t.text_primary),
                );
                ui.label(
                    RichText::new("Stars, collections and local folders are not affected.")
                        .size(FONT_BODY)
                        .color(t.text_muted),
                );
                ui.add_space(12.0);
                let (reset, cancel) = modal_actions(ui, &t, "Reset", "Cancel");
                if reset {
                    self.settings = AppSettings::default();
                    apply_theme_visuals(ctx, self.settings.theme);
                    self.applied_theme = Some(self.settings.theme);
                    if self.always_on_top {
                        self.toggle_always_on_top(ctx);
                    }
                    self.save_state();
                    self.set_toast("Settings reset".to_string(), now);
                    self.show_reset_confirm = false;
                }
                if cancel {
                    self.show_reset_confirm = false;
                }
            });
        if !open {
            self.show_reset_confirm = false;
        }
    }

    fn render_shortcuts_modal(&mut self, ctx: &egui::Context) {
        let t = self.tokens();
        let mut open = true;
        modal_window("Keyboard Shortcuts")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(MODAL_W);
                egui::Grid::new("shortcuts_grid")
                    .num_columns(2)
                    .spacing(Vec2::new(16.0, 4.0))
                    .show(ui, |ui| {
                        for (key, what) in SHORTCUTS {
                            ui.label(RichText::new(*key).size(FONT_BODY).color(t.text_bright));
                            ui.label(RichText::new(*what).size(FONT_BODY).color(t.text_primary));
                            ui.end_row();
                        }
                    });
            });
        if !open {
            self.show_shortcuts_modal = false;
        }
    }

    fn render_search_and_tabs(&mut self, ui: &mut Ui, _now: f64) {
        let t = self.tokens();
        ui.horizontal_centered(|ui| {
            // Search bar: white container, radius 4, height 32.
            let bar_w = self.settings.search_bar_size.clamp(150.0, 600.0);
            let has_filters = self.settings.search_in != SearchIn::AllColumns
                || self.sort_col != SortColumn::BestMatch
                || !self.exclude_words.trim().is_empty()
                || !self.match_exactly.trim().is_empty();
            let popup_id = Id::new("advanced_search_popup");
            let autocomplete_id = Id::new("search_autocomplete");
            let edit_id = Id::new("search_edit");
            let frame_ir = Frame::new()
                .fill(t.search_surface)
                .corner_radius(CornerRadius::from(RADIUS))
                .inner_margin(Margin {
                    left: 0,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    ui.set_width(bar_w);
                    ui.set_min_height(32.0);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        self.render_advanced_search_button(ui, has_filters, popup_id);
                        // 1x32 divider between the mode button and the edit.
                        let (div_rect, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 32.0), Sense::hover());
                        ui.painter().rect_filled(div_rect, 0.0, t.search_divider);
                        let mut query = self.current_tab().search_query.clone();
                        // Per-mode search bar placeholders.
                        let placeholder = match self.settings.search_mode {
                            SearchMode::Keywords => "Search sounds using keywords...",
                            SearchMode::Balanced => "Type keywords or describe a sound...",
                            SearchMode::NaturalLanguage => {
                                "Describe the sound you're looking for..."
                            }
                        };
                        // Reserve the trailing widgets so the bar never grows when
                        // the discard circle or the history arrows appear.
                        let mut reserve = 8.0;
                        if !query.trim().is_empty() {
                            reserve += 14.0;
                        }
                        if self.search_history.len() > 1 {
                            reserve += 30.0;
                        }
                        let edit = egui::TextEdit::singleline(&mut query)
                            .id(edit_id)
                            .hint_text(RichText::new(placeholder).color(t.search_hint))
                            // Black at 0.8 alpha on white; placeholder at 0.4.
                            .text_color(t.search_text)
                            .frame(false)
                            .desired_width(ui.available_width() - reserve);
                        // The bar is light in every theme; the themed (dark) selection fill
                        // would hide the dark text it highlights.
                        let resp = ui
                            .scope(|ui| {
                                ui.visuals_mut().selection.bg_fill = t.search_selection;
                                ui.add(edit)
                            })
                            .inner;
                        if resp.changed() {
                            self.current_tab_mut().search_query = query.clone();
                            if matches!(
                                self.current_tab().view,
                                ViewKind::Home | ViewKind::Settings(_)
                            ) && !query.trim().is_empty()
                            {
                                self.navigate_current_tab(ViewKind::AllLocal, "Search");
                            }
                        }
                        // Enter records the search in the history, newest first.
                        // egui 0.32 reports focus already lost on the frame Enter is pressed.
                        if (resp.has_focus() || resp.lost_focus())
                            && ui.input(|i| i.key_pressed(Key::Enter))
                        {
                            let trimmed = query.trim().to_string();
                            if !trimmed.is_empty() && !self.search_history.contains(&trimmed) {
                                self.search_history.insert(0, trimmed);
                                self.search_history.truncate(12);
                                self.save_state();
                            }
                            self.search_history_pos = 0;
                        }
                        // Escape clears focus and closes the autocomplete popup.
                        if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                            resp.surrender_focus();
                            if custom_popup_open(ui.ctx(), autocomplete_id) {
                                set_custom_popup(ui.ctx(), autocomplete_id, false);
                            }
                        }
                        // Down plays the first result while the popup is closed.
                        if resp.has_focus()
                            && ui.input(|i| i.key_pressed(Key::ArrowDown))
                            && !custom_popup_open(ui.ctx(), autocomplete_id)
                        {
                            if let Some(idx) = self.filtered_sounds().first() {
                                let id = self.sounds[*idx].id.clone();
                                self.select_sound(&id, true);
                            }
                        }
                        // Discard (clear): 12x12 circle, black 0.6, hover 0.8. The x
                        // matches the nav arrows' stroke weight.
                        if !query.trim().is_empty() {
                            let (r, sr) =
                                ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::click());
                            if sr.has_focus() {
                                paint_focus_ring(ui, r.expand(2.0), RADIUS_PILL, &self.tokens());
                            }
                            let bg_a = if sr.hovered() { 204 } else { 153 };
                            ui.painter().circle_filled(
                                r.center(),
                                5.5,
                                t.scrim.gamma_multiply(bg_a as f32 / 255.0),
                            );
                            let x_a = if sr.hovered() { 255 } else { 179 };
                            let c = r.center();
                            let x_col = t.on_scrim.gamma_multiply(x_a as f32 / 255.0);
                            let x_stroke = Stroke::new(1.5_f32, x_col);
                            ui.painter().line_segment(
                                [c - Vec2::new(2.2, 2.2), c + Vec2::new(2.2, 2.2)],
                                x_stroke,
                            );
                            ui.painter().line_segment(
                                [c + Vec2::new(2.2, -2.2), c + Vec2::new(-2.2, 2.2)],
                                x_stroke,
                            );
                            if sr.clicked() {
                                self.current_tab_mut().search_query = String::new();
                            }
                        }
                        // History back/forward, only when there is history to traverse.
                        if self.search_history.len() > 1 {
                            // spacing 4 after the discard per the container layout.
                            ui.add_space(2.0);
                            let (r, sr) =
                                ui.allocate_exact_size(Vec2::new(10.0, 16.0), Sense::click());
                            let can_back = self.search_history_pos + 1 < self.search_history.len();
                            if sr.hovered() && can_back {
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::from(RADIUS_SM),
                                    t.scrim.gamma_multiply(13.0 / 255.0),
                                );
                            }
                            if sr.has_focus() {
                                paint_focus_ring(ui, r, RADIUS_SM, &self.tokens());
                            }
                            let col = self.nav_arrow_color(can_back);
                            Self::paint_nav_arrow(ui, r, true, col);
                            if sr.clicked() {
                                self.history_step(true);
                            }
                            // 6px total gap between back and forward arrows.
                            ui.add_space(4.0);
                            let (r, sr) =
                                ui.allocate_exact_size(Vec2::new(10.0, 16.0), Sense::click());
                            let can_fwd = self.search_history_pos > 0;
                            if sr.hovered() && can_fwd {
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::from(RADIUS_SM),
                                    t.scrim.gamma_multiply(13.0 / 255.0),
                                );
                            }
                            if sr.has_focus() {
                                paint_focus_ring(ui, r, RADIUS_SM, &self.tokens());
                            }
                            let col = self.nav_arrow_color(can_fwd);
                            Self::paint_nav_arrow(ui, r, false, col);
                            if sr.clicked() {
                                self.history_step(false);
                            }
                        }
                        // Autocomplete: history suggestions in a white popup below the bar
                        // at the container width. Row height derived (combo items).
                        let ql = query.trim().to_ascii_lowercase();
                        let suggestions: Vec<String> = self
                            .search_history
                            .iter()
                            .filter(|h| {
                                ql.is_empty() || h.to_ascii_lowercase().starts_with(ql.as_str())
                            })
                            .take(8)
                            .cloned()
                            .collect();
                        if resp.has_focus() && !suggestions.is_empty() {
                            set_custom_popup(ui.ctx(), autocomplete_id, true);
                        } else if !resp.has_focus()
                            && custom_popup_open(ui.ctx(), autocomplete_id)
                            && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released())
                        {
                            // Pressing a suggestion moves focus out of the edit before
                            // the row receives its click on release.
                            set_custom_popup(ui.ctx(), autocomplete_id, false);
                        }
                        // Context menu: search history and bar size per the QLineEdit menu.
                        let t = self.tokens();
                        resp.context_menu(|ui| {
                            Self::menu_item_visuals(ui, &t);
                            let hist: Vec<String> = self.search_history.clone();
                            // Greyed out (not an empty popup) until something is recorded.
                            ui.add_enabled_ui(!hist.is_empty(), |ui| {
                                menu_submenu(ui, "Search history", |ui| {
                                    Self::menu_item_visuals(ui, &t);
                                    for h in &hist {
                                        if ui.button(h).clicked() {
                                            let q = h.clone();
                                            self.recall_search(&q);
                                            ui.close();
                                        }
                                    }
                                });
                            });
                            menu_submenu(ui, "Search bar size", |ui| {
                                Self::menu_item_visuals(ui, &t);
                                for (label, w) in
                                    [("Normal", 420.0), ("Large", 510.0), ("Extra large", 600.0)]
                                {
                                    if ui.button(label).clicked() {
                                        self.settings.search_bar_size = w;
                                        self.save_state();
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("Custom");
                                    let mut w = self.settings.search_bar_size;
                                    let dr =
                                        ui.add(egui::DragValue::new(&mut w).range(150.0..=600.0));
                                    if dr.changed() {
                                        self.settings.search_bar_size = w;
                                        self.save_state();
                                    }
                                });
                            });
                        });
                        suggestions
                    })
                    .inner
                });

            // Autocomplete popup below the bar container:
            // white item container, radius 4, the container's width. Drawn as an
            // explicit Area because egui's popup builds its frame from the parent
            // style, which would paint the dark menu ring. The memory flag stays
            // the open state so Escape and row clicks keep working.
            // Keyboard focus ring: the bar is a custom white frame around a frameless edit.
            if ui.memory(|m| m.has_focus(edit_id)) {
                ui.painter().rect_stroke(
                    frame_ir.response.rect,
                    CornerRadius::from(RADIUS),
                    Stroke::new(2.0_f32, self.tokens().focus_ring),
                    egui::StrokeKind::Middle,
                );
            }
            let suggestions = frame_ir.inner;
            if !suggestions.is_empty() && custom_popup_open(ui.ctx(), autocomplete_id) {
                let bar = frame_ir.response.rect;
                // Fill the bar's lower corner cutouts where it joins the popup.
                ui.painter().rect_filled(
                    Rect::from_min_max(bar.left_bottom() - Vec2::new(0.0, 4.0), bar.right_bottom()),
                    0.0,
                    Color32::WHITE,
                );
                let mut close = false;
                let area = egui::Area::new(Id::new("search_autocomplete_area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(bar.left_bottom())
                    .constrain(false)
                    .show(ui.ctx(), |ui| {
                        let bottom_corners = CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: 4,
                            se: 4,
                        };
                        egui::Frame::new()
                            .fill(t.search_surface)
                            .corner_radius(bottom_corners)
                            .show(ui, |ui| {
                                ui.set_width(bar.width());
                                ui.spacing_mut().item_spacing.y = 0.0;
                                // Fixed 24px row height for autocomplete suggestions.
                                for (index, s) in suggestions.iter().enumerate() {
                                    let (r, sr) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 24.0),
                                        Sense::click(),
                                    );
                                    if sr.hovered() {
                                        ui.painter().rect_filled(
                                            r,
                                            if index + 1 == suggestions.len() {
                                                bottom_corners
                                            } else {
                                                CornerRadius::from(RADIUS_XS)
                                            },
                                            t.search_row_hover,
                                        );
                                    }
                                    ui.painter().text(
                                        r.left_center() + Vec2::new(8.0, 0.0),
                                        egui::Align2::LEFT_CENTER,
                                        s,
                                        FontId::proportional(FONT_BODY),
                                        t.search_text,
                                    );
                                    if sr.clicked() {
                                        self.recall_search(s);
                                        ui.memory_mut(|m| m.surrender_focus(edit_id));
                                        close = true;
                                    }
                                }
                            });
                    });
                // Clicks on the bar itself keep the popup open so typing and the
                // discard button still work; only a click elsewhere closes it.
                let outside = ui.input(|i| {
                    i.pointer
                        .any_click()
                        .then(|| i.pointer.interact_pos())
                        .flatten()
                });
                if let Some(pos) = outside {
                    if !area.response.rect.contains(pos) && !frame_ir.response.rect.contains(pos) {
                        close = true;
                    }
                }
                if close {
                    set_custom_popup(ui.ctx(), autocomplete_id, false);
                }
            }

            ui.add_space(6.0);

            // Browser tabs strip (src/ui/tabs_bar.rs); leave room for the utility buttons.
            let strip_room = (ui.available_width() - 80.0).max(0.0);
            self.render_tabs_strip(ui, strip_room, _now);

            // Right-aligned utility buttons
            let t = self.tokens();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let in_settings = matches!(self.current_tab().view, ViewKind::Settings(_));
                let gear_btn =
                    egui::Button::new(RichText::new("⚙").size(FONT_TITLE).color(if in_settings {
                        t.accent
                    } else {
                        t.text_secondary
                    }))
                    .fill(t.bg_raised)
                    .min_size(SIZE_NAV_BTN);
                if ui.add(gear_btn).on_hover_text("Settings").clicked() {
                    if in_settings {
                        self.navigate_current_tab(ViewKind::Home, "Home");
                    } else {
                        self.navigate_current_tab(
                            ViewKind::Settings(SettingsSection::Appearance),
                            "Settings",
                        );
                    }
                }

                let wf_color = if self.show_waveform_panel {
                    t.accent
                } else {
                    t.text_secondary
                };
                let wf_btn = egui::Button::new(RichText::new("").size(FONT_H2))
                    .fill(t.bg_raised)
                    .min_size(SIZE_NAV_BTN);
                let wf_resp = ui.add(wf_btn);
                // Mini waveform, painter-drawn because font coverage for wave
                // characters is unreliable across the fallback chain.
                // Inset by the live button content padding so it optically matches
                // the glyph buttons beside it.
                let pad = ui.style().spacing.button_padding;
                let wf_inner = Rect::from_min_max(wf_resp.rect.min + pad, wf_resp.rect.max - pad);
                let wf_c = wf_inner.center();
                let bar_w = wf_inner.width() * 0.15;
                let pitch = wf_inner.width() * 0.19;
                let wf_start = wf_c.x - (bar_w + pitch * 4.0) / 2.0;
                for (i, hf) in [0.17, 0.38, 0.55, 0.38, 0.17].iter().enumerate() {
                    let h = wf_inner.height() * hf;
                    let x = wf_start + i as f32 * pitch;
                    ui.painter().rect_filled(
                        Rect::from_min_size(Pos2::new(x, wf_c.y - h / 2.0), Vec2::new(bar_w, h)),
                        CornerRadius::from(RADIUS_XS),
                        wf_color,
                    );
                }
                if wf_resp.on_hover_text("Toggle Waveform Player").clicked() {
                    self.show_waveform_panel = !self.show_waveform_panel;
                }
            });
        });
    }

    /// Recall a past search: set the query and navigate like typing does.
    /// Step through search history: `back` goes to older entries.
    fn history_step(&mut self, back: bool) {
        let len = self.search_history.len();
        if back {
            if self.search_history_pos + 1 >= len {
                return;
            }
            self.search_history_pos += 1;
        } else {
            if self.search_history_pos == 0 {
                return;
            }
            self.search_history_pos -= 1;
        }
        let q = self.search_history[self.search_history_pos].clone();
        self.recall_search(&q);
    }

    fn recall_search(&mut self, query: &str) {
        let q = query.to_string();
        self.current_tab_mut().search_query = q.clone();
        if matches!(
            self.current_tab().view,
            ViewKind::Home | ViewKind::Settings(_)
        ) && !q.trim().is_empty()
        {
            self.navigate_current_tab(ViewKind::AllLocal, "Search");
        }
    }

    fn nav_arrow_color(&self, enabled: bool) -> Color32 {
        let t = self.tokens();
        if enabled {
            t.search_text
        } else {
            t.search_text_disabled
        }
    }

    /// A back/forward arrow inside a 10x16 box.
    fn paint_nav_arrow(ui: &mut Ui, r: Rect, left: bool, col: Color32) {
        let cy = r.center().y;
        let x0 = r.left();
        let tip_x = if left { x0 + 2.0 } else { x0 + 8.0 };
        let tail_x = if left { x0 + 8.0 } else { x0 + 2.0 };
        let stroke = Stroke::new(1.5_f32, col);
        ui.painter()
            .line_segment([Pos2::new(tip_x, cy), Pos2::new(tail_x, cy)], stroke);
        ui.painter().line_segment(
            [Pos2::new(tip_x, cy), Pos2::new(x0 + 5.0, cy - 3.5)],
            stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(tip_x, cy), Pos2::new(x0 + 5.0, cy + 3.5)],
            stroke,
        );
    }

    /// The 44x32 mode/dots button opening the advanced search popup.
    fn render_advanced_search_button(&mut self, ui: &mut Ui, has_filters: bool, popup_id: Id) {
        let t = self.tokens();
        let (r, sr) = ui.allocate_exact_size(SIZE_SEARCH_MODE_BTN, Sense::click());
        if sr.hovered() {
            ui.painter().rect_filled(r, 0.0, t.search_row_hover);
        }
        // Keyboard focus ring, inset so the bar frame does not clip it.
        if sr.has_focus() {
            paint_focus_ring(ui, r.shrink(1.0), RADIUS, &t);
        }
        // hasFilters tints the icon; otherwise 0.6 black on white.
        let tint = if has_filters { t.accent } else { t.search_icon };
        // Magnifier mode icon, 18x18 box at the button's left margin 8.
        let mc = r.left_center() + Vec2::new(15.0, 0.0);
        ui.painter()
            .circle_stroke(mc, 4.5, Stroke::new(1.5_f32, tint));
        ui.painter().line_segment(
            [mc + Vec2::new(3.5, 3.5), mc + Vec2::new(7.0, 7.0)],
            Stroke::new(1.5_f32, tint),
        );
        // Three vertical dots, 16x16, spacing 2 after the magnifier.
        let dc = r.left_center() + Vec2::new(8.0 + 18.0 + 2.0 + 8.0, 0.0);
        for i in -1..=1 {
            ui.painter()
                .circle_filled(dc + Vec2::new(0.0, i as f32 * 4.0), 1.5, tint);
        }
        if sr.clicked() {
            self.advanced_search_open = !self.advanced_search_open;
        }
        if self.advanced_search_open {
            self.render_advanced_search_popup(ui, popup_id, &sr);
        }
    }

    /// One search mode selector card: compact height, vertically centered icon and labels.
    fn render_mode_card(
        &mut self,
        ui: &mut Ui,
        width: f32,
        mode: SearchMode,
        title: &str,
        subtitle: &str,
    ) {
        let t = self.tokens();
        let active = self.settings.search_mode == mode;
        // Natural language is unavailable until the local model milestone lands.
        let unavailable = mode == SearchMode::NaturalLanguage;
        let sense = if unavailable {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (r, sr) = ui.allocate_exact_size(Vec2::new(width, 44.0), sense);
        let (bg, stroke) = if active {
            (t.accent, Stroke::NONE)
        } else if unavailable {
            (t.bg_surface, Stroke::new(1.0_f32, t.border))
        } else if sr.hovered() {
            (t.bg_hover, Stroke::new(1.0_f32, t.border_strong))
        } else {
            (t.bg_raised, Stroke::new(1.0_f32, t.border))
        };
        ui.painter().rect(
            r,
            CornerRadius::from(RADIUS_MD),
            bg,
            stroke,
            egui::StrokeKind::Middle,
        );
        if sr.has_focus() {
            paint_focus_ring(ui, r.shrink(1.0), RADIUS_MD, &t);
        }
        let (title_col, sub_col) = if active {
            (t.on_accent, t.on_accent_muted)
        } else if unavailable {
            (t.text_muted, t.text_muted)
        } else {
            (t.text_bright, t.text_secondary)
        };
        // Icon centered vertically in a 24px slot on the left.
        let ic = Pos2::new(r.left() + 18.0, r.center().y);
        match mode {
            SearchMode::NaturalLanguage => {
                let b = Rect::from_center_size(ic + Vec2::new(0.0, -1.5), Vec2::new(14.0, 9.5));
                ui.painter()
                    .rect_filled(b, CornerRadius::from(RADIUS_XS), title_col);
                let tail = [
                    Pos2::new(b.left() + 3.0, b.bottom()),
                    Pos2::new(b.left() + 3.0, b.bottom() + 4.0),
                    Pos2::new(b.left() + 7.5, b.bottom()),
                ];
                ui.painter().add(Shape::convex_polygon(
                    tail.to_vec(),
                    title_col,
                    Stroke::NONE,
                ));
            }
            SearchMode::Balanced => {
                ui.painter().line_segment(
                    [Pos2::new(ic.x - 7.0, ic.y), Pos2::new(ic.x + 7.0, ic.y)],
                    Stroke::new(1.6_f32, title_col),
                );
                ui.painter()
                    .circle_filled(Pos2::new(ic.x + 2.5, ic.y), 3.3, title_col);
            }
            SearchMode::Keywords => {
                for (i, w) in [14.0_f32, 9.5, 12.0].iter().enumerate() {
                    let y = ic.y - 4.0 + i as f32 * 4.0;
                    ui.painter().line_segment(
                        [Pos2::new(ic.x - 7.0, y), Pos2::new(ic.x - 7.0 + *w, y)],
                        Stroke::new(1.5_f32, title_col),
                    );
                }
            }
        }
        let text_x = r.left() + 34.0;
        ui.painter().text(
            Pos2::new(text_x, r.center().y - 6.5),
            egui::Align2::LEFT_CENTER,
            title,
            FontId::proportional(FONT_BODY),
            title_col,
        );
        ui.painter().text(
            Pos2::new(text_x, r.center().y + 7.5),
            egui::Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(FONT_SMALL),
            sub_col,
        );
        if sr.clicked() && !unavailable {
            self.settings.search_mode = mode;
            self.save_state();
        }
    }

    /// Advanced search options popover below the mode button.
    /// Uses an independent `Area` rather than `egui::popup_below_widget` because egui's
    /// memory only tracks a single popup ID at a time, so opening a `ComboBox` inside a
    /// `popup_below_widget` would immediately close the parent popup.
    fn render_advanced_search_popup(&mut self, ui: &mut Ui, popup_id: Id, anchor: &egui::Response) {
        let t = self.tokens();
        let had_child_popup = egui::Popup::is_any_open(ui.ctx());
        let pos = anchor.rect.left_bottom() + Vec2::new(0.0, 4.0);
        let mut close_requested = false;
        let area_resp = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .constrain(true)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style())
                    .fill(t.bg_menu)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .corner_radius(CornerRadius::from(RADIUS_MD))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(516.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            ui.label(
                                RichText::new("Search mode")
                                    .size(FONT_BODY)
                                    .color(t.text_secondary)
                                    .strong(),
                            );
                            let card_w = ((ui.available_width() - 16.0) / 3.0).floor();
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                self.render_mode_card(
                                    ui,
                                    card_w,
                                    SearchMode::NaturalLanguage,
                                    "Natural Language",
                                    "Describe it in plain words",
                                );
                                self.render_mode_card(
                                    ui,
                                    card_w,
                                    SearchMode::Balanced,
                                    "Balanced",
                                    "Keywords & description",
                                );
                                self.render_mode_card(
                                    ui,
                                    card_w,
                                    SearchMode::Keywords,
                                    "Keywords",
                                    "Match keywords only",
                                );
                            });
                            // Attention-tinted status pill while natural language is unavailable.
                            let pill_w = ui.available_width();
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(pill_w, 32.0), Sense::hover());
                            ui.painter().rect(
                                r,
                                CornerRadius::from(RADIUS),
                                t.danger_bg,
                                Stroke::new(1.0_f32, t.border),
                                egui::StrokeKind::Middle,
                            );
                            ui.painter().circle_filled(
                                r.left_center() + Vec2::new(12.0, 0.0),
                                3.0,
                                t.text_alert,
                            );
                            ui.painter().text(
                                r.left_center() + Vec2::new(24.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                "Natural language search is coming in a future update",
                                FontId::proportional(FONT_BODY),
                                t.text_primary,
                            );
                            // Both toggles are stored but inert until local ranking / synonym engines land.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 18.0;
                                themed_checkbox_row(
                                    ui,
                                    &mut self.settings.smart_sort,
                                    "Smart Sort",
                                    "Relevance ranking, inert locally for now",
                                    &t,
                                );
                                themed_checkbox_row(
                                    ui,
                                    &mut self.settings.thesaurus,
                                    "Thesaurus",
                                    "Synonym expansion, inert locally for now",
                                    &t,
                                );
                            });

                            let label_w = 92.0;
                            let control_w = (ui.available_width() - label_w - 8.0).max(180.0);
                            let grid = egui::Grid::new("advanced_search_grid")
                                .num_columns(2)
                                .min_col_width(label_w)
                                .spacing(Vec2::new(8.0, 8.0));
                            grid.show(ui, |ui| {
                                ui.label(
                                    RichText::new("Search in")
                                        .size(FONT_BODY)
                                        .color(t.text_secondary),
                                );
                                let scope = self.settings.search_in;
                                egui::ComboBox::from_id_salt("search_in_scope")
                                    .width(160.0)
                                    .selected_text(scope.label())
                                    .show_ui(ui, |ui| {
                                        for v in SearchIn::ALL {
                                            ui.selectable_value(
                                                &mut self.settings.search_in,
                                                v,
                                                v.label(),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(
                                    RichText::new("Sort by")
                                        .size(FONT_BODY)
                                        .color(t.text_secondary),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    egui::ComboBox::from_id_salt("sort_by_col")
                                        .width(160.0)
                                        .selected_text(self.sort_col.label())
                                        .show_ui(ui, |ui| {
                                            for v in SortColumn::ALL {
                                                ui.selectable_value(
                                                    &mut self.sort_col,
                                                    v,
                                                    v.label(),
                                                );
                                            }
                                        });
                                    let order_label = if self.sort_asc { "A-Z" } else { "Z-A" };
                                    egui::ComboBox::from_id_salt("sort_order")
                                        .width(72.0)
                                        .selected_text(order_label)
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut self.sort_asc, true, "A-Z");
                                            ui.selectable_value(&mut self.sort_asc, false, "Z-A");
                                        });
                                });
                                ui.end_row();

                                ui.label(
                                    RichText::new("Exclude words")
                                        .size(FONT_BODY)
                                        .color(t.text_secondary),
                                );
                                render_tag_input(
                                    ui,
                                    Id::new("exclude_words_tags"),
                                    &mut self.exclude_words,
                                    &mut self.exclude_words_draft,
                                    "Type word, press , or Enter",
                                    control_w,
                                    &t,
                                );
                                ui.end_row();

                                ui.label(
                                    RichText::new("Match exactly")
                                        .size(FONT_BODY)
                                        .color(t.text_secondary),
                                );
                                render_tag_input(
                                    ui,
                                    Id::new("match_exactly_tags"),
                                    &mut self.match_exactly,
                                    &mut self.match_exactly_draft,
                                    "Type word, press , or Enter",
                                    control_w,
                                    &t,
                                );
                                ui.end_row();
                            });

                            ui.add_space(2.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if ui
                                    .add_sized(
                                        SIZE_DIALOG_BTN,
                                        egui::Button::new(
                                            RichText::new("Search")
                                                .size(FONT_BODY)
                                                .color(t.on_accent)
                                                .strong(),
                                        )
                                        .fill(t.accent)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::from(RADIUS)),
                                    )
                                    .clicked()
                                {
                                    commit_tag_draft(
                                        &mut self.exclude_words,
                                        &mut self.exclude_words_draft,
                                    );
                                    commit_tag_draft(
                                        &mut self.match_exactly,
                                        &mut self.match_exactly_draft,
                                    );
                                    close_requested = true;
                                }
                                if ui
                                    .add_sized(
                                        SIZE_DIALOG_BTN,
                                        egui::Button::new(
                                            RichText::new("Reset")
                                                .size(FONT_BODY)
                                                .color(t.text_primary),
                                        )
                                        .fill(t.bg_widget_inactive)
                                        .stroke(Stroke::new(1.0_f32, t.border))
                                        .corner_radius(CornerRadius::from(RADIUS)),
                                    )
                                    .clicked()
                                {
                                    self.settings.search_in = SearchIn::AllColumns;
                                    self.sort_col = SortColumn::BestMatch;
                                    self.sort_asc = true;
                                    self.exclude_words.clear();
                                    self.exclude_words_draft.clear();
                                    self.match_exactly.clear();
                                    self.match_exactly_draft.clear();
                                    self.settings.smart_sort = false;
                                    self.settings.thesaurus = true;
                                }
                            });
                        });
                    });
            });

        let has_child_popup = egui::Popup::is_any_open(ui.ctx());
        let clicked_outside = !anchor.clicked()
            && !had_child_popup
            && !has_child_popup
            && ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| {
                        !area_resp.response.rect.contains(p) && !anchor.rect.contains(p)
                    })
            });
        let escape_pressed =
            !had_child_popup && !has_child_popup && ui.input(|i| i.key_pressed(Key::Escape));
        if close_requested || clicked_outside || escape_pressed {
            commit_tag_draft(&mut self.exclude_words, &mut self.exclude_words_draft);
            commit_tag_draft(&mut self.match_exactly, &mut self.match_exactly_draft);
            self.advanced_search_open = false;
        }
    }

    /// Cycles the sidebar through its four display modes.
    fn render_sidebar_mode_toggle(&mut self, ui: &mut Ui, t: &UiTokens) {
        let mode = self.settings.sidebar_mode;
        // A small glyph button, not a row: it must not read as a clickable library.
        // Minimized centres it in the narrow rail; otherwise it sits at the right edge.
        let size = Vec2::splat(24.0);
        let (rect, resp) = if mode == SidebarMode::Minimized {
            // Full-width row for layout, but the hit/hover area is only the glyph square.
            let (row, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), size.y), Sense::hover());
            let rect = Rect::from_center_size(row.center(), size);
            (
                rect,
                ui.interact(rect, Id::new("sidebar_mode_toggle"), Sense::click()),
            )
        } else {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.allocate_exact_size(size, Sense::click())
            })
            .inner
        };
        if resp.hovered() {
            ui.painter().rect_filled(rect, RADIUS, t.row_hover_bg);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "\u{2194}",
            FontId::proportional(FONT_BODY),
            if resp.hovered() {
                t.text_primary
            } else {
                t.text_secondary
            },
        );
        let clicked = resp
            .on_hover_text(format!("Sidebar mode: {} (click to cycle)", mode.label()))
            .clicked();
        if clicked {
            self.settings.sidebar_mode = mode.next();
            self.save_state();
        }
        ui.add_space(6.0);
    }

    /// NavOnly / Minimized: top-level destinations, no expandable trees.
    fn render_nav_sidebar(&mut self, ui: &mut Ui, compact: bool) {
        let t = self.tokens();
        let view = self.current_tab().view.clone();
        let items: [(ViewKind, &str, &str, SidebarIcon); 4] = [
            (ViewKind::Home, "Home", "H", SidebarIcon::None),
            (ViewKind::AllLocal, "Local", "L", SidebarIcon::Folder),
            (ViewKind::Starred, "Starred", "S", SidebarIcon::Star),
            (
                ViewKind::MyCollectionsGrid,
                "My Collections",
                "C",
                SidebarIcon::Dot(t.accent),
            ),
        ];
        for (kind, full, short, icon) in items {
            let selected = view == kind;
            let resp = if compact {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                if selected {
                    ui.painter().rect_filled(rect, RADIUS, t.bg_pill_active);
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, RADIUS, t.row_hover_bg);
                }
                let active = selected || resp.hovered();
                let c = rect.center();
                match icon {
                    SidebarIcon::Star => paint_sidebar_star(
                        ui.painter(),
                        c,
                        if active { t.text_bright } else { t.text_muted },
                    ),
                    SidebarIcon::Folder => paint_folder_icon(
                        ui.painter(),
                        c,
                        if selected { t.accent } else { t.text_muted },
                    ),
                    SidebarIcon::Dot(col) => {
                        ui.painter().circle_filled(c, 4.5, col);
                    }
                    _ => {
                        ui.painter().text(
                            c,
                            egui::Align2::CENTER_CENTER,
                            short,
                            FontId::proportional(FONT_BODY),
                            if selected {
                                t.text_bright
                            } else {
                                t.text_primary
                            },
                        );
                    }
                }
                resp.on_hover_text(full)
            } else {
                sidebar_row_resp(ui, full, selected, icon, &t)
            };
            if resp.clicked() {
                self.navigate_current_tab(kind, full);
            }
        }
    }

    fn render_main_sidebar(&mut self, ui: &mut Ui, now: f64) {
        let t = self.tokens();
        // Reserve the scrollbar gutter so it never covers the header "+" buttons.
        ui.spacing_mut().scroll.floating = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Top Home link
            let is_home = matches!(self.current_tab().view, ViewKind::Home);
            if sidebar_row(ui, "Home", is_home, SidebarIcon::None, &t) {
                self.navigate_current_tab(ViewKind::Home, "Home");
            }
            ui.add_space(10.0);

            // LIBRARIES header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("LIBRARIES")
                        .size(FONT_SMALL)
                        .color(t.text_muted)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+").size(FONT_H2).color(t.text_secondary),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Add local sound folder")
                        .clicked()
                    {
                        self.add_local_folder_dialog(now);
                    }
                });
            });
            ui.add_space(2.0);

            let tree = self.pack_tree();
            let local_expanded = self.local_library_open && !tree.is_empty();
            let local_open_t = ui.ctx().animate_bool_with_time(
                Id::new("local_library_expand"),
                local_expanded,
                0.16,
            );
            let is_all_local = matches!(self.current_tab().view, ViewKind::AllLocal);
            if sidebar_row(
                ui,
                "Local",
                is_all_local,
                SidebarIcon::Chevron(local_open_t),
                &t,
            ) {
                if !tree.is_empty() {
                    self.local_library_open = !self.local_library_open;
                }
                self.navigate_current_tab(ViewKind::AllLocal, "Local");
            }

            let current_view = self.current_tab().view.clone();
            let mut remove_folder_idx: Option<usize> = None;
            let mut rescan_requested = false;
            let mut delete_collection: Option<String> = None;
            let mut remove_history: Option<String> = None;
            let mut clear_history = false;
            let row_step = 24.0 + ui.spacing().item_spacing.y;

            if local_open_t > 0.0 && !tree.is_empty() {
                let anim_full_h = if local_open_t < 1.0 {
                    let item_gap = ui.spacing().item_spacing.y;
                    Some(
                        tree.iter()
                            .map(|(pack, subfolders)| {
                                let expanded = self.expanded_packs.contains(pack);
                                let sub_h = if expanded && !subfolders.is_empty() {
                                    subfolders.len() as f32 * row_step + item_gap
                                } else {
                                    0.0
                                };
                                row_step + sub_h
                            })
                            .sum::<f32>(),
                    )
                } else {
                    None
                };

                let render_tree = |ui: &mut Ui| {
                    for (pack, subfolders) in tree {
                        let expanded = self.expanded_packs.contains(&pack);
                        let open_t = ui.ctx().animate_bool_with_time(
                            Id::new(("pack_expand", pack.as_str())),
                            expanded,
                            0.16,
                        );
                        let is_pack_selected = current_view == ViewKind::Pack(pack.clone());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.add_space(4.0);
                            if sidebar_chevron_button(ui, open_t, &t) {
                                if expanded {
                                    self.expanded_packs.remove(&pack);
                                } else {
                                    self.expanded_packs.insert(pack.clone());
                                }
                            }
                            let enabled = self.enabled_packs.entry(pack.clone()).or_insert(true);
                            themed_checkbox(ui, enabled, &t);
                            let resp = sidebar_row_resp(
                                ui,
                                &pack,
                                is_pack_selected,
                                SidebarIcon::Folder,
                                &t,
                            );
                            if resp.clicked() {
                                self.navigate_current_tab(
                                    ViewKind::Pack(pack.clone()),
                                    pack.clone(),
                                );
                            }
                            let root_idx = self.local_folders.iter().position(|f| {
                                f.file_name().and_then(|n| n.to_str()) == Some(pack.as_str())
                            });
                            let pack_dir = self.sidebar_dir(&pack, None);
                            resp.context_menu(|ui| {
                                if let Some(dir) = &pack_dir {
                                    sidebar_path_menu(ui, dir);
                                    ui.separator();
                                }
                                if ui.button("Rescan library").clicked() {
                                    ui.close();
                                    rescan_requested = true;
                                }
                                if let Some(idx) = root_idx {
                                    if ui.button("Remove folder from library").clicked() {
                                        ui.close();
                                        remove_folder_idx = Some(idx);
                                    }
                                }
                            });
                        });

                        if open_t > 0.0 && !subfolders.is_empty() {
                            let full_h = subfolders.len() as f32 * row_step;
                            let ease = 1.0 - (1.0 - open_t).powi(3); // easeOutCubic
                            let shown_h = (full_h * ease).max(1.0);
                            let (clip_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), shown_h),
                                Sense::hover(),
                            );
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(Rect::from_min_size(
                                        clip_rect.min,
                                        Vec2::new(clip_rect.width(), full_h),
                                    ))
                                    .layout(Layout::top_down(Align::LEFT)),
                            );
                            child.set_clip_rect(clip_rect.intersect(ui.clip_rect()));
                            for sub in subfolders {
                                let selected = current_view
                                    == ViewKind::Subfolder {
                                        pack: pack.clone(),
                                        subfolder: sub.clone(),
                                    };
                                child.horizontal(|ui| {
                                    ui.add_space(34.0);
                                    let resp = sidebar_row_resp(
                                        ui,
                                        &sub,
                                        selected,
                                        SidebarIcon::Folder,
                                        &t,
                                    );
                                    if resp.clicked() {
                                        self.navigate_current_tab(
                                            ViewKind::Subfolder {
                                                pack: pack.clone(),
                                                subfolder: sub.clone(),
                                            },
                                            sub.clone(),
                                        );
                                    }
                                    if let Some(dir) = self.sidebar_dir(&pack, Some(&sub)) {
                                        resp.context_menu(|ui| sidebar_path_menu(ui, &dir));
                                    }
                                });
                            }
                        }
                    }
                };

                if let Some(full_h) = anim_full_h {
                    let ease = 1.0 - (1.0 - local_open_t).powi(3);
                    let shown_h = (full_h * ease).max(1.0);
                    let (clip_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), shown_h),
                        Sense::hover(),
                    );
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_min_size(
                                clip_rect.min,
                                Vec2::new(clip_rect.width(), full_h),
                            ))
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    child.set_clip_rect(clip_rect.intersect(ui.clip_rect()));
                    render_tree(&mut child);
                } else {
                    render_tree(ui);
                }
            }

            ui.add_space(14.0);

            if let Some(idx) = remove_folder_idx {
                self.remove_local_folder(idx, now);
            }
            if rescan_requested {
                self.rescan_local_folders(now);
            }

            // COLLECTIONS header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("COLLECTIONS")
                        .size(FONT_SMALL)
                        .color(t.text_muted)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+").size(FONT_H2).color(t.text_secondary),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Create new collection")
                        .clicked()
                    {
                        self.show_new_collection_modal = true;
                    }
                });
            });
            ui.add_space(2.0);

            let is_starred = current_view == ViewKind::Starred;
            if sidebar_row(
                ui,
                &format!("Starred  ({})", self.starred_ids.len()),
                is_starred,
                SidebarIcon::Star,
                &t,
            ) {
                self.navigate_current_tab(ViewKind::Starred, "Starred");
            }

            #[cfg(target_arch = "wasm32")]
            {
                let is_curated = matches!(
                    current_view,
                    ViewKind::CuratedCollectionsGrid | ViewKind::CuratedCollection(_)
                );
                if sidebar_row(
                    ui,
                    "Curated Collections",
                    is_curated,
                    SidebarIcon::Dot(t.accent),
                    &t,
                ) {
                    self.navigate_current_tab(
                        ViewKind::CuratedCollectionsGrid,
                        "Curated Collections",
                    );
                }
            }

            let cols_expanded = self.collections_open && !self.collections.is_empty();
            let cols_open_t = ui.ctx().animate_bool_with_time(
                Id::new("my_collections_expand"),
                cols_expanded,
                0.16,
            );
            let is_my_cols = current_view == ViewKind::MyCollectionsGrid;
            if sidebar_row(
                ui,
                "My Collections",
                is_my_cols,
                SidebarIcon::Chevron(cols_open_t),
                &t,
            ) {
                if !self.collections.is_empty() {
                    self.collections_open = !self.collections_open;
                }
                self.navigate_current_tab(ViewKind::MyCollectionsGrid, "My Collections");
            }

            if cols_open_t > 0.0 && !self.collections.is_empty() {
                let cols_snapshot = self.collections.clone();
                let full_h = cols_snapshot.len() as f32 * row_step;
                let ease = 1.0 - (1.0 - cols_open_t).powi(3);
                let shown_h = (full_h * ease).max(1.0);
                let (clip_rect, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), shown_h), Sense::hover());
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            clip_rect.min,
                            Vec2::new(clip_rect.width(), full_h),
                        ))
                        .layout(Layout::top_down(Align::LEFT)),
                );
                child.set_clip_rect(clip_rect.intersect(ui.clip_rect()));
                for col in cols_snapshot {
                    let selected = current_view == ViewKind::UserCollection(col.id.clone());
                    child.horizontal(|ui| {
                        ui.add_space(16.0);
                        let dot = Color32::from_rgb(col.color[0], col.color[1], col.color[2]);
                        let resp =
                            sidebar_row_resp(ui, &col.name, selected, SidebarIcon::Dot(dot), &t);
                        if resp.clicked() {
                            self.navigate_current_tab(
                                ViewKind::UserCollection(col.id.clone()),
                                col.name.clone(),
                            );
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Delete collection").clicked() {
                                ui.close();
                                delete_collection = Some(col.id.clone());
                            }
                        });
                    });
                }
            }
            if let Some(id) = delete_collection {
                self.delete_collection(&id, now);
                if self.collections.is_empty() {
                    self.collections_open = false;
                }
            }

            ui.add_space(14.0);

            // ACTIVITY header
            ui.label(
                RichText::new("ACTIVITY")
                    .size(FONT_SMALL)
                    .color(t.text_muted)
                    .strong(),
            );
            ui.add_space(2.0);
            let hist_expanded = self.search_history_open && !self.search_history.is_empty();
            let hist_open_t = ui.ctx().animate_bool_with_time(
                Id::new("search_history_expand"),
                hist_expanded,
                0.16,
            );
            if sidebar_row(
                ui,
                "Search history",
                false,
                SidebarIcon::Chevron(hist_open_t),
                &t,
            ) && !self.search_history.is_empty()
            {
                self.search_history_open = !self.search_history_open;
            }
            if hist_open_t > 0.0 && !self.search_history.is_empty() {
                let history = self.search_history.clone();
                let full_h = history.len() as f32 * row_step;
                let ease = 1.0 - (1.0 - hist_open_t).powi(3);
                let shown_h = (full_h * ease).max(1.0);
                let (clip_rect, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), shown_h), Sense::hover());
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            clip_rect.min,
                            Vec2::new(clip_rect.width(), full_h),
                        ))
                        .layout(Layout::top_down(Align::LEFT)),
                );
                child.set_clip_rect(clip_rect.intersect(ui.clip_rect()));
                for h in history {
                    child.horizontal(|ui| {
                        ui.add_space(18.0);
                        let resp = sidebar_row_resp(
                            ui,
                            &format!("🔍 {}", h),
                            false,
                            SidebarIcon::None,
                            &t,
                        );
                        if resp.clicked() {
                            self.current_tab_mut().search_query = h.clone();
                            self.navigate_current_tab(ViewKind::AllLocal, format!("Search: {}", h));
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Remove from history").clicked() {
                                ui.close();
                                remove_history = Some(h.clone());
                            }
                            if ui.button("Clear history").clicked() {
                                ui.close();
                                clear_history = true;
                            }
                        });
                    });
                }
            }
            if clear_history {
                self.search_history.clear();
                self.search_history_open = false;
                self.save_state();
            } else if let Some(h) = remove_history {
                self.search_history.retain(|x| x != &h);
                if self.search_history.is_empty() {
                    self.search_history_open = false;
                }
                self.save_state();
            }
        });
    }

    fn render_settings_sidebar(&mut self, ui: &mut Ui) {
        let t = self.tokens();
        if sidebar_row(ui, "<  Back to Sounds", false, SidebarIcon::None, &t) {
            self.navigate_current_tab(ViewKind::Home, "Home");
            return;
        }
        ui.add_space(12.0);
        let cur = match self.current_tab().view {
            ViewKind::Settings(s) => s,
            _ => SettingsSection::Appearance,
        };
        let groups: [(&str, &[(SettingsSection, &str)]); 3] = [
            (
                "GENERAL",
                &[
                    (SettingsSection::Appearance, "Appearance / Themes"),
                    (SettingsSection::Accessibility, "Accessibility"),
                    (SettingsSection::AudioDevice, "Audio Device"),
                    (SettingsSection::Playback, "Playback"),
                    (SettingsSection::Waveform, "Waveform"),
                    (SettingsSection::ChannelSelector, "Channel Selector"),
                    (SettingsSection::Search, "Search"),
                    (SettingsSection::Operation, "Operation"),
                    (SettingsSection::Export, "Export"),
                    (SettingsSection::Plugins, "Plugins (CLAP / VST3 / AU)"),
                ],
            ),
            (
                "DATABASE",
                &[
                    (SettingsSection::LocalDatabase, "Local Database"),
                    (SettingsSection::Columns, "Columns"),
                    (SettingsSection::Ucs, "Universal Category System (UCS)"),
                ],
            ),
            (
                "APPLICATION",
                &[
                    (SettingsSection::Update, "Update"),
                    (SettingsSection::Reset, "Reset Settings"),
                ],
            ),
        ];
        for (gi, (title, items)) in groups.iter().enumerate() {
            if gi > 0 {
                ui.add_space(12.0);
            }
            ui.label(
                RichText::new(*title)
                    .size(FONT_SMALL)
                    .color(t.text_muted)
                    .strong(),
            );
            for (sec, label) in items.iter() {
                if sidebar_row(ui, label, cur == *sec, SidebarIcon::None, &t) {
                    self.settings_filter.clear();
                    self.navigate_current_tab(ViewKind::Settings(*sec), "Settings");
                }
            }
        }
    }

    fn render_home_view(&mut self, ui: &mut Ui, now: f64) {
        let t = self.tokens();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new("Collections")
                    .size(FONT_TITLE)
                    .color(t.text_secondary),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = GAP_CARD_GRID;
                if home_card(ui, "Starred", "star", t.card_badge, &t) {
                    self.navigate_current_tab(ViewKind::Starred, "Starred");
                }
                if home_card(ui, "My Collections", "globe", t.card_badge, &t) {
                    self.navigate_current_tab(ViewKind::MyCollectionsGrid, "My Collections");
                }
                #[cfg(target_arch = "wasm32")]
                if home_card(
                    ui,
                    "Curated Collections",
                    "wave_circle",
                    t.card_badge_teal,
                    &t,
                ) {
                    self.navigate_current_tab(
                        ViewKind::CuratedCollectionsGrid,
                        "Curated Collections",
                    );
                }
            });

            ui.add_space(28.0);
            ui.label(
                RichText::new("Libraries")
                    .size(FONT_TITLE)
                    .color(t.text_secondary),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = GAP_CARD_GRID;
                if home_card(ui, "Local", "drive", t.card_badge, &t) {
                    self.navigate_current_tab(ViewKind::AllLocal, "Local");
                }
                if home_card(ui, "Add Folder", "folder_plus", t.card_badge_slate, &t) {
                    self.add_local_folder_dialog(now);
                }
                if home_card(ui, "Settings", "sliders", t.card_badge, &t) {
                    self.navigate_current_tab(
                        ViewKind::Settings(SettingsSection::Appearance),
                        "Settings",
                    );
                }
            });
        });
    }

    fn render_curated_grid(&mut self, ui: &mut Ui) {
        let t = self.tokens();
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Home").color(t.text_secondary).size(FONT_H2))
                        .frame(false),
                )
                .clicked()
            {
                self.navigate_current_tab(ViewKind::Home, "Home");
            }
            ui.label(
                RichText::new("/  Curated Collections")
                    .color(t.text_primary)
                    .size(FONT_H2),
            );
        });
        ui.add_space(12.0);
        let curated = self.curated.clone();
        let art = self.settings.collection_art_style;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = GAP_CARD_GRID;
                for c in curated {
                    let tex = self.avatar_cache.get_or_load(&ctx, art, c.name);
                    if curated_card(ui, &c, tex.as_ref(), &t) {
                        self.navigate_current_tab(
                            ViewKind::CuratedCollection(c.id.to_string()),
                            c.name,
                        );
                    }
                }
            });
        });
    }

    fn render_my_collections_grid(&mut self, ui: &mut Ui) {
        let t = self.tokens();
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Home").color(t.text_secondary).size(FONT_H2))
                        .frame(false),
                )
                .clicked()
            {
                self.navigate_current_tab(ViewKind::Home, "Home");
            }
            ui.label(
                RichText::new("/  My Collections")
                    .color(t.text_primary)
                    .size(FONT_H2),
            );
        });
        ui.add_space(12.0);
        let cols = self.collections.clone();
        let art = self.settings.collection_art_style;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = GAP_CARD_GRID;
                for c in cols {
                    let tex = self.avatar_cache.get_or_load(&ctx, art, &c.name);
                    if collection_sphere_card(
                        ui,
                        &c.name,
                        Color32::from_rgb(c.color[0], c.color[1], c.color[2]),
                        c.sound_ids.len(),
                        tex.as_ref(),
                        &t,
                    ) {
                        self.navigate_current_tab(
                            ViewKind::UserCollection(c.id.clone()),
                            c.name.clone(),
                        );
                    }
                }
                if home_card(ui, "+ New Collection", "folder_plus", t.card_badge_dim, &t) {
                    self.show_new_collection_modal = true;
                }
            });
        });
    }

    fn render_sound_table_view(&mut self, ui: &mut Ui, now: f64) {
        let t = self.tokens();
        let filtered = self.filtered_sounds();

        // Breadcrumb + Result count + Quick actions bar
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Home").color(t.text_secondary).size(FONT_H2))
                        .frame(false),
                )
                .clicked()
            {
                self.navigate_current_tab(ViewKind::Home, "Home");
            }
            let crumb = match &self.current_tab().view {
                ViewKind::AllLocal => " /  Local".to_string(),
                ViewKind::Pack(p) => format!(" /  Local  /  {}", p),
                ViewKind::Subfolder { pack, subfolder } => {
                    format!(" /  Local  /  {}  /  {}", pack, subfolder)
                }
                ViewKind::Starred => " /  Starred".to_string(),
                ViewKind::UserCollection(cid) => {
                    let name = self
                        .collections
                        .iter()
                        .find(|c| c.id == *cid)
                        .map(|c| c.name.as_str())
                        .unwrap_or("Collection");
                    format!(" /  My Collections  /  {}", name)
                }
                ViewKind::CuratedCollection(cid) => {
                    let name = self
                        .curated
                        .iter()
                        .find(|c| c.id == cid.as_str())
                        .map(|c| c.name)
                        .unwrap_or("Curated");
                    format!(" /  Curated Collections  /  {}", name)
                }
                _ => String::new(),
            };
            ui.label(RichText::new(crumb).color(t.text_primary).size(FONT_H2));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("🎲").size(FONT_H2).color(t.text_secondary),
                        )
                        .fill(t.bg_raised)
                        .corner_radius(CornerRadius::from(RADIUS_LG)),
                    )
                    .on_hover_text("Pick a random sound")
                    .clicked()
                    && !filtered.is_empty()
                {
                    let pick = ((now * 1000.0) as usize) % filtered.len();
                    let id = self.sounds[filtered[pick]].id.clone();
                    self.select_sound(&id, true);
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{} results", filtered.len()))
                        .size(FONT_H2)
                        .color(t.text_secondary),
                );
                ui.add_space(6.0);
                // 24x24 font size cycle: small -> medium -> large -> small.
                let level = self.settings.file_list_font_size.min(2) as usize;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::splat(FL_TOPBAR_BTN), Sense::click());
                let resp = resp.on_hover_text(format!(
                    "File list font size: {} (click to change)",
                    ["Small", "Medium", "Large"][level]
                ));
                let bg = if resp.hovered() {
                    t.bg_hover
                } else {
                    t.bg_surface
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::from(RADIUS), bg);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "A",
                    FontId::proportional([10.0, 13.0, 16.0][level]),
                    if resp.hovered() {
                        t.text_bright
                    } else {
                        t.text_secondary
                    },
                );
                if resp.clicked() {
                    self.settings.file_list_font_size = ((level + 1) % 3) as u8;
                    self.save_state();
                }
            });
        });

        ui.add_space(8.0);

        let cols: Vec<FileColumn> = self.settings.columns.shown.clone();
        let fs = self.settings.file_list_font_size.min(2) as usize;
        let font_px = [12.0, 14.0, 16.0][fs];
        let row_h = if fs == 0 { 18.0 } else { 30.0 };
        let grid = self.settings.file_list_grid_lines;
        // Default width never clips the header label plus its sort arrow.
        let auto_w = |ui: &Ui, c: FileColumn| -> f32 {
            let label = format!("{}  ▼", c.label().to_uppercase());
            let tw = ui.fonts(|f| {
                f.layout_no_wrap(
                    label,
                    FontId::proportional(FONT_SMALL),
                    Color32::PLACEHOLDER,
                )
                .size()
                .x
            });
            c.default_width().max((tw + 20.0).ceil())
        };
        let widths: Vec<f32> = cols
            .iter()
            .map(|c| {
                self.settings
                    .columns
                    .custom_width(*c)
                    .unwrap_or_else(|| auto_w(ui, *c))
            })
            .collect();
        let total_w = FL_ZONE_W + widths.iter().sum::<f32>();
        let avail_w = ui.available_width();
        let list_w = total_w.max(avail_w);

        let mut clicked_sound: Option<String> = None;
        let mut action: Option<(String, RowAction)> = None;
        let mut sort_click: Option<SortColumn> = None;
        let mut resize_req: Option<(FileColumn, f32)> = None;
        let mut move_req: Option<(FileColumn, usize)> = None;
        let mut toggle_req: Option<(FileColumn, bool)> = None;
        let mut reset_widths = false;
        let mut reset_one: Option<FileColumn> = None;
        let shown_now = self.settings.columns.clone();
        let sort_col = self.sort_col;
        let sort_asc = self.sort_asc;

        egui::ScrollArea::horizontal()
            .id_salt("file_list_h")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(list_w);
                ui.spacing_mut().item_spacing.y = 0.0;

                // Header: #202020 sections, 10px text, radius 4 on the outer corners.
                let (hrect, _) =
                    ui.allocate_exact_size(Vec2::new(list_w, FL_HEADER_H), Sense::hover());
                ui.painter()
                    .rect_filled(hrect, CornerRadius::from(RADIUS), t.bg_surface);
                let mut x = hrect.left() + FL_ZONE_W;
                let col_lefts: Vec<f32> = widths
                    .iter()
                    .scan(x, |acc, w| {
                        let l = *acc;
                        *acc += w;
                        Some(l)
                    })
                    .collect();
                for (ci, col) in cols.iter().enumerate() {
                    let cw = widths[ci];
                    let r =
                        Rect::from_min_size(Pos2::new(x, hrect.top()), Vec2::new(cw, FL_HEADER_H));
                    x += cw;
                    let sort = file_column_sort(*col);
                    let resp = ui.interact(
                        r,
                        ui.id().with(("fl_hdr", col.label())),
                        Sense::click_and_drag(),
                    );
                    let active = sort.is_some() && sort == Some(sort_col);
                    let colour = if active {
                        t.text_bright
                    } else if resp.hovered() {
                        t.text_secondary
                    } else {
                        t.text_muted
                    };
                    let arrow = if active {
                        if sort_asc {
                            "  ▲"
                        } else {
                            "  ▼"
                        }
                    } else {
                        ""
                    };
                    ui.painter().with_clip_rect(r).text(
                        Pos2::new(r.left() + 10.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{}{}", col.label().to_uppercase(), arrow),
                        FontId::proportional(FONT_SMALL),
                        colour,
                    );
                    if resp.clicked() {
                        sort_click = sort;
                    }
                    // Thin divider, inset top and bottom, so sections read as separate.
                    ui.painter().vline(
                        r.right() - 0.5,
                        (r.top() + FL_HEADER_DIVIDER_INSET)
                            ..=(r.bottom() - FL_HEADER_DIVIDER_INSET),
                        Stroke::new(FL_HEADER_DIVIDER_W, t.border),
                    );

                    // Drag the header body to reorder; a line marks the drop slot.
                    if resp.dragged() || resp.drag_stopped() {
                        if let Some(p) = ui.ctx().pointer_latest_pos() {
                            let to = col_lefts
                                .iter()
                                .zip(&widths)
                                .filter(|(l, w)| **l + **w * 0.5 < p.x)
                                .count();
                            if resp.drag_stopped() {
                                // Removing the dragged column shifts later slots left by one.
                                let dest = if to > ci { to - 1 } else { to };
                                if dest != ci {
                                    move_req = Some((*col, dest));
                                }
                            } else {
                                let line_x = if to < cols.len() {
                                    col_lefts[to]
                                } else {
                                    x_end_of(&col_lefts, &widths)
                                };
                                // Dim the dragged header and mark the slot with a line the
                                // same inset as the dividers so it sits on top of one cleanly.
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::ZERO,
                                    self.tokens().drag_wash,
                                );
                                ui.painter().vline(
                                    line_x,
                                    (hrect.top() + FL_HEADER_DIVIDER_INSET)
                                        ..=(hrect.bottom() - FL_HEADER_DIVIDER_INSET),
                                    Stroke::new(FL_DRAG_MARKER_W, t.accent),
                                );
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            }
                        }
                    }

                    // Right-edge grip resizes the column.
                    let grip = Rect::from_min_size(
                        Pos2::new(r.right() - 4.0, r.top()),
                        Vec2::new(FL_RESIZE_GRIP_W, FL_HEADER_H),
                    );
                    let grip_resp =
                        ui.interact(grip, ui.id().with(("fl_grip", col.label())), Sense::drag());
                    if grip_resp.hovered() || grip_resp.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
                        ui.painter().vline(
                            r.right() - 0.5,
                            (r.top() + FL_HEADER_DIVIDER_INSET)
                                ..=(r.bottom() - FL_HEADER_DIVIDER_INSET),
                            Stroke::new(FL_HEADER_DIVIDER_W, t.text_secondary),
                        );
                    }
                    if grip_resp.dragged() {
                        resize_req = Some((*col, cw + grip_resp.drag_delta().x));
                    }
                    if grip_resp.double_clicked() {
                        reset_one = Some(*col);
                    }

                    resp.context_menu(|ui| {
                        Self::menu_item_visuals(ui, &t);
                        ui.set_min_width(200.0);
                        for c in FileColumn::ALL {
                            let mut on = shown_now.has(c);
                            if Self::menu_checkbox(ui, &mut on, c.label()).changed() {
                                toggle_req = Some((c, on));
                            }
                        }
                        ui.separator();
                        if ui.button("Reset column widths").clicked() {
                            reset_widths = true;
                            ui.close();
                        }
                    });
                }
                ui.add_space(4.0);

                let n = filtered.len();
                egui::ScrollArea::vertical()
                    .id_salt("file_list_v")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, n, |ui, rows| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for row in rows {
                            let s = &self.sounds[filtered[row]];
                            let selected = self.selected_sound_id.as_deref() == Some(s.id.as_str());
                            let starred = self.starred_ids.contains(&s.id);
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(list_w, row_h), Sense::click());
                            let popup_id = ui.id().with(("fl_popup", row));
                            let menu_open = custom_popup_open(ui.ctx(), popup_id);
                            let hovered = resp.hovered() || menu_open;
                            if !s.metadata.is_empty() {
                                let groups = metadata_groups(&s.metadata);
                                resp.clone()
                                    .on_hover_ui(|ui| render_metadata_card(ui, &groups, &t));
                            }
                            let rounding = CornerRadius {
                                nw: if row == 0 { 4 } else { 0 },
                                ne: if row == 0 { 4 } else { 0 },
                                sw: if row + 1 == n { 4 } else { 0 },
                                se: if row + 1 == n { 4 } else { 0 },
                            };
                            let painter = ui.painter();
                            if selected {
                                painter.rect_filled(rect, rounding, t.row_selected_bg);
                            } else if hovered {
                                painter.rect_filled(rect, rounding, t.row_hover_bg);
                            }
                            let text_col = if selected {
                                t.row_selected_fg
                            } else if hovered {
                                t.text_primary
                            } else {
                                t.text_secondary
                            };
                            let grid_col = t.grid_line;

                            // Star zone (18..48) and menu zone (0..18).
                            let menu_rect =
                                Rect::from_min_size(rect.min, Vec2::new(FL_MENU_END, row_h));
                            let star_rect = Rect::from_min_size(
                                rect.min + Vec2::new(FL_STAR_START, 0.0),
                                Vec2::new(FL_STAR_END - FL_STAR_START, row_h),
                            );
                            let menu_resp = ui.interact(
                                menu_rect,
                                ui.id().with(("fl_menu", row)),
                                Sense::click(),
                            );
                            let star_resp = ui.interact(
                                star_rect,
                                ui.id().with(("fl_star", row)),
                                Sense::click(),
                            );
                            let painter = ui.painter();
                            if hovered || selected || menu_resp.has_focus() {
                                let dot = if menu_resp.hovered() {
                                    t.text_bright
                                } else {
                                    text_col
                                };
                                for dy in [-4.0_f32, 0.0, 4.0] {
                                    painter.circle_filled(
                                        menu_rect.center() + Vec2::new(0.0, dy),
                                        1.2,
                                        dot,
                                    );
                                }
                            }
                            if starred || hovered || selected {
                                painter.text(
                                    star_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if starred { "★" } else { "☆" },
                                    FontId::proportional(font_px + 2.0),
                                    if starred {
                                        t.star_active
                                    } else if star_resp.hovered() {
                                        t.text_bright
                                    } else {
                                        text_col
                                    },
                                );
                            }
                            if star_resp.clicked() {
                                action = Some((s.id.clone(), RowAction::ToggleStar));
                            } else if resp.clicked() && !menu_resp.hovered() {
                                clicked_sound = Some(s.id.clone());
                            }

                            let mut x = rect.left() + FL_ZONE_W;
                            for (ci, col) in cols.iter().enumerate() {
                                let cw = widths[ci];
                                let cell = Rect::from_min_size(
                                    Pos2::new(x, rect.top()),
                                    Vec2::new(cw, row_h),
                                );
                                x += cw;
                                let txt = col.cell_text(s);
                                if !txt.is_empty() {
                                    ui.painter()
                                        .with_clip_rect(
                                            cell.shrink2(Vec2::new(0.0, 0.0)).intersect(rect),
                                        )
                                        .text(
                                            Pos2::new(cell.left() + 7.0, cell.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            txt,
                                            FontId::proportional(font_px),
                                            text_col,
                                        );
                                }
                                if grid {
                                    ui.painter().vline(
                                        cell.right() - 0.5,
                                        cell.y_range(),
                                        Stroke::new(1.0_f32, grid_col),
                                    );
                                }
                            }
                            if grid {
                                ui.painter().hline(
                                    rect.x_range(),
                                    rect.bottom() - 0.5,
                                    Stroke::new(1.0_f32, grid_col),
                                );
                            }

                            // Own popup (not egui's shared context menu, which closed again as
                            // soon as another row ran): opens from the dots or a right click.
                            let ctx = ui.ctx().clone();
                            if menu_resp.clicked() {
                                ctx.data_mut(|d| d.insert_temp(popup_id, menu_rect.left_bottom()));
                                set_custom_popup(ui.ctx(), popup_id, true);
                            } else if resp.secondary_clicked() {
                                if let Some(p) = resp.interact_pointer_pos() {
                                    ctx.data_mut(|d| d.insert_temp(popup_id, p));
                                    set_custom_popup(ui.ctx(), popup_id, true);
                                }
                            }
                            let mut chosen: Option<RowAction> = None;
                            if custom_popup_open(ui.ctx(), popup_id) {
                                let pos = ctx
                                    .data(|d| d.get_temp::<Pos2>(popup_id))
                                    .unwrap_or(rect.left_bottom());
                                let area = egui::Area::new(popup_id)
                                    .order(egui::Order::Foreground)
                                    .fixed_pos(pos)
                                    .show(&ctx, |ui| {
                                        Frame::menu(ui.style()).show(ui, |ui| {
                                            ui.set_min_width(220.0);
                                            chosen = Self::row_menu(
                                                ui,
                                                starred,
                                                s.file_path.is_some(),
                                                s.is_local_disk && s.file_path.is_some(),
                                                &t,
                                            );
                                        });
                                    });
                                let outside_press = ctx.input(|i| i.pointer.any_pressed())
                                    && !area.response.contains_pointer();
                                if chosen.is_some()
                                    || outside_press
                                    || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                                {
                                    set_custom_popup(ui.ctx(), popup_id, false);
                                }
                            }
                            if let Some(a) = chosen {
                                action = Some((s.id.clone(), a));
                            }
                        }
                    });
            });

        if let Some(col) = sort_click {
            self.toggle_sort(col);
        }
        if let Some((col, w)) = resize_req {
            self.settings.columns.set_width(col, w);
        }
        if let Some((col, to)) = move_req {
            self.settings.columns.move_to(col, to);
        }
        if let Some((col, on)) = toggle_req {
            self.settings.columns.set(col, on);
        }
        if reset_widths {
            self.settings.columns.reset_widths();
        }
        if let Some(col) = reset_one {
            self.settings.columns.widths.retain(|(c, _)| *c != col);
        }
        if let Some((id, act)) = action {
            self.apply_row_action(&id, act, now);
        }
        if let Some(id) = clicked_sound {
            self.select_sound(&id, true);
        }
    }

    /// Row context menu for sound items.
    fn row_menu(
        ui: &mut Ui,
        starred: bool,
        has_file: bool,
        renamable: bool,
        t: &UiTokens,
    ) -> Option<RowAction> {
        Self::menu_item_visuals(ui, t);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.visuals_mut().widgets.hovered.weak_bg_fill = t.bg_menu_hover;
        ui.visuals_mut().widgets.hovered.bg_fill = t.bg_menu_hover;
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
        let mut chosen = None;
        let mut item = |ui: &mut Ui, label: &str, shortcut: &str, enabled: bool, act: RowAction| {
            let btn = egui::Button::new(label)
                .shortcut_text(shortcut)
                .min_size(Vec2::new(ui.available_width(), 22.0));
            if ui.add_enabled(enabled, btn).clicked() {
                chosen = Some(act);
            }
        };
        item(
            ui,
            if starred { "Unflag" } else { "Flag" },
            "F",
            true,
            RowAction::ToggleStar,
        );
        #[cfg(not(target_arch = "wasm32"))]
        let reveal = has_file;
        #[cfg(target_arch = "wasm32")]
        let reveal = false;
        item(
            ui,
            "Show in Explorer",
            "Ctrl+Shift+R",
            reveal,
            RowAction::Reveal,
        );
        item(
            ui,
            "Browse this folder",
            "Ctrl+Shift+F",
            true,
            RowAction::BrowseFolder,
        );
        ui.separator();
        item(ui, "Remove", "Backspace", true, RowAction::Remove);
        item(ui, "Rename", "Ctrl+E", renamable, RowAction::Rename);
        item(
            ui,
            "Shuffle search results",
            "Ctrl+L",
            true,
            RowAction::Shuffle,
        );
        chosen
    }

    fn apply_row_action(&mut self, sound_id: &str, action: RowAction, now: f64) {
        match action {
            RowAction::ToggleStar => {
                if !self.starred_ids.remove(sound_id) {
                    self.starred_ids.insert(sound_id.to_string());
                }
                self.save_state();
            }
            RowAction::Reveal => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(path) = self
                    .sounds
                    .iter()
                    .find(|s| s.id == sound_id)
                    .and_then(|s| s.file_path.clone())
                {
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        // Explorer needs `/select,"path"` unmangled and backslashes only.
                        let native = path.display().to_string().replace('/', "\\");
                        let _ = std::process::Command::new("explorer")
                            .raw_arg(format!("/select,\"{}\"", native))
                            .spawn();
                    }
                    #[cfg(not(windows))]
                    if let Some(dir) = path.parent() {
                        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                    }
                }
            }
            RowAction::BrowseFolder => {
                if let Some(s) = self.sounds.iter().find(|s| s.id == sound_id) {
                    let (pack, subfolder) = (s.pack_name.clone(), s.subfolder.clone());
                    let title = subfolder.clone();
                    self.navigate_current_tab(ViewKind::Subfolder { pack, subfolder }, title);
                } else {
                    self.set_toast("Sound not found", now);
                }
            }
            RowAction::Remove => self.remove_sound(sound_id, now),
            RowAction::Rename => {
                if let Some(s) = self.sounds.iter().find(|s| s.id == sound_id) {
                    if s.is_local_disk && s.file_path.is_some() {
                        self.rename_dialog = Some((s.id.clone(), s.name.clone(), None));
                    } else {
                        self.set_toast("Only files on disk can be renamed", now);
                    }
                }
            }
            RowAction::Shuffle => {
                let seed = (now * 1_000_000.0) as u64 | 1;
                let q = self.current_tab().search_query.trim().to_ascii_lowercase();
                self.sort_col = SortColumn::BestMatch;
                self.shuffle_state = Some((seed, q));
                self.set_toast("Results shuffled", now);
            }
        }
    }

    /// Hide a sound from the library (the file stays on disk) and move the selection to a
    /// neighbouring row.
    fn remove_sound(&mut self, sound_id: &str, now: f64) {
        let filtered = self.filtered_sounds();
        let pos = filtered.iter().position(|&i| self.sounds[i].id == sound_id);
        let next = pos.and_then(|p| {
            filtered
                .get(p + 1)
                .or_else(|| p.checked_sub(1).and_then(|q| filtered.get(q)))
                .map(|&i| self.sounds[i].id.clone())
        });
        self.removed_ids.insert(sound_id.to_string());
        if self.selected_sound_id.as_deref() == Some(sound_id) {
            self.audio.stop();
            match next {
                Some(id) => self.select_sound(&id, false),
                None => {
                    self.selected_sound_id = None;
                    self.active_decoded = None;
                    self.active_waveform = None;
                }
            }
        }
        self.save_state();
        self.set_toast(
            "Removed from library (Settings > Local Database to restore)",
            now,
        );
    }

    fn render_rename_dialog(&mut self, ctx: &egui::Context, now: f64) {
        let t = self.tokens();
        let Some((id, mut text, mut err)) = self.rename_dialog.clone() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        modal_window("Rename file")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(MODAL_W);
                ui.label("New name (extension is kept):");
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY));
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    apply = true;
                }
                if let Some(e) = &err {
                    ui.label(RichText::new(e).color(t.text_alert));
                }
                ui.add_space(8.0);
                let (modal_ok, modal_cancel) = modal_actions(ui, &t, "Rename", "Cancel");
                if modal_ok {
                    apply = true;
                }
                if modal_cancel {
                    cancel = true;
                }
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        if cancel {
            self.rename_dialog = None;
        } else if apply {
            match self.rename_sound(&id, text.trim(), now) {
                Ok(()) => self.rename_dialog = None,
                Err(e) => {
                    err = Some(e);
                    self.rename_dialog = Some((id, text, err));
                }
            }
        } else {
            self.rename_dialog = Some((id, text, err));
        }
    }

    /// Rename the file on disk and carry the sound's identity (stars, collections, selection)
    /// over to the new path.
    fn rename_sound(&mut self, sound_id: &str, new_stem: &str, now: f64) -> Result<(), String> {
        validate_file_stem(new_stem).map_err(|e| e.to_string())?;
        let idx = self
            .sounds
            .iter()
            .position(|s| s.id == sound_id)
            .ok_or("Sound no longer exists")?;
        let old_path = self.sounds[idx]
            .file_path
            .clone()
            .ok_or("This sound has no file on disk")?;
        if self.sounds[idx].name == new_stem {
            return Ok(());
        }
        let ext = old_path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let new_path = old_path.with_file_name(format!("{new_stem}{ext}"));
        if new_path.exists() {
            return Err("A file with that name already exists".into());
        }
        std::fs::rename(&old_path, &new_path).map_err(|e| format!("Rename failed: {e}"))?;
        let new_id = format!("file:{}", new_path.display());
        {
            let s = &mut self.sounds[idx];
            s.name = new_stem.to_string();
            s.file_path = Some(new_path);
            s.id = new_id.clone();
        }
        if self.starred_ids.remove(sound_id) {
            self.starred_ids.insert(new_id.clone());
        }
        if self.removed_ids.remove(sound_id) {
            self.removed_ids.insert(new_id.clone());
        }
        for c in &mut self.collections {
            for id in &mut c.sound_ids {
                if id == sound_id {
                    *id = new_id.clone();
                }
            }
        }
        if self.selected_sound_id.as_deref() == Some(sound_id) {
            self.selected_sound_id = Some(new_id);
        }
        self.index_wanted = true;
        self.save_state();
        self.set_toast(format!("Renamed to {new_stem}{ext}"), now);
        Ok(())
    }

    fn toggle_sort(&mut self, col: SortColumn) {
        self.shuffle_state = None;
        if self.sort_col == col {
            self.sort_asc = !self.sort_asc;
        } else {
            self.sort_col = col;
            self.sort_asc = true;
        }
    }

    /// Drag the sidebar's right edge to resize it.
    fn render_sidebar_grip(&mut self, ui: &mut Ui, t: &UiTokens) {
        let inner = ui.max_rect();
        // The panel frame adds a 10px side margin and 8px vertical margin around `inner`.
        let right = inner.right() + 10.0;
        let grip = Rect::from_min_max(
            egui::pos2(right - SPLITTER_HIT, inner.top() - 8.0),
            egui::pos2(right, inner.bottom() + 8.0),
        );
        let resp = ui
            .interact(grip, Id::new("sidebar_grip"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        paint_splitter_handle(ui, t, &resp, true);
        self.sidebar_dragging = resp.dragged();
        if resp.dragged() {
            self.sidebar_w =
                (self.sidebar_w + resp.drag_delta().x).clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        }
    }

    fn render_player_resize_grip(&mut self, ui: &mut Ui) {
        // Drag the top edge to resize; below the NORMAL threshold the pane snaps to compact.
        let panel = ui.max_rect();
        let grip = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 4.0));
        let resp = ui
            .interact(grip, Id::new("player_grip"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let t = self.tokens();
        paint_splitter_handle(ui, &t, &resp, false);
        if resp.dragged() {
            let cur = self.player_drag_h.unwrap_or(panel.height());
            self.player_drag_h =
                Some((cur - resp.drag_delta().y).clamp(PLAYER_COMPACT_H, PLAYER_MAX_H));
        }
        if resp.drag_stopped() {
            if let Some(h) = self.player_drag_h.take() {
                if h < PLAYER_NORMAL_MIN {
                    self.player_compact = true;
                } else {
                    self.player_compact = false;
                    self.player_normal_h = h;
                }
                ui.ctx()
                    .animate_value_with_time(Id::new("player_h"), h, 0.0);
            }
        }
    }

    fn render_waveform_player(&mut self, ui: &mut Ui, now: f64) {
        let Some(sound_id) = self.selected_sound_id.clone() else {
            return;
        };
        let Some(item) = self.sounds.iter().find(|s| s.id == sound_id).cloned() else {
            return;
        };
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        // The canvas takes whatever the strip and bar leave, so they stay pinned to the bottom
        // while the pane animates; it is only drawn once it is tall enough to be useful.
        let canvas_h = (ui.available_height() - INFO_STRIP_H - PLAYBAR_H).max(0.0);
        if canvas_h < 20.0 {
            ui.add_space(canvas_h);
        } else {
            let t = self.tokens();
            // Interactive Waveform + Spectrogram Canvas
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), canvas_h),
                Sense::click_and_drag(),
            );
            let painter = ui.painter_at(rect);

            // Background
            painter.rect_filled(rect, 4.0, t.wave_bg);
            painter.rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0_f32, t.wave_border),
                egui::StrokeKind::Middle,
            );

            // Spectrogram overlay (behind waveform)
            if self.settings.show_spectrogram {
                if let Some(wf) = &self.active_waveform {
                    let cols = wf.spectrogram.len().max(1);
                    let bands = wf.spectrogram[0].len().max(1);
                    let cw = rect.width() / cols as f32;
                    let bh = rect.height() / bands as f32;
                    for (c, col_vals) in wf.spectrogram.iter().enumerate() {
                        for (b, &energy) in col_vals.iter().enumerate() {
                            if energy > 0.08 {
                                let y_bot = rect.bottom() - b as f32 * bh;
                                let cell = Rect::from_min_max(
                                    Pos2::new(rect.left() + c as f32 * cw, y_bot - bh),
                                    Pos2::new(rect.left() + (c + 1) as f32 * cw + 0.5, y_bot + 0.5),
                                );
                                let (r, g, bl) = if t.spectrogram_warm {
                                    (
                                        (120.0 + energy * 135.0).min(255.0) as u8,
                                        (45.0 + energy * 115.0).min(255.0) as u8,
                                        (24.0 + energy * 50.0).min(255.0) as u8,
                                    )
                                } else {
                                    (
                                        (energy * 180.0) as u8,
                                        (energy * 95.0) as u8,
                                        (80.0 + energy * 165.0).min(255.0) as u8,
                                    )
                                };
                                let a = (energy * 95.0) as u8;
                                painter.rect_filled(
                                    cell,
                                    0.0,
                                    Color32::from_rgba_unmultiplied(r, g, bl, a),
                                );
                            }
                        }
                    }
                }
            }

            // Center zero-line
            let mid_y = rect.center().y;
            painter.line_segment(
                [
                    Pos2::new(rect.left(), mid_y),
                    Pos2::new(rect.right(), mid_y),
                ],
                Stroke::new(1.0_f32, t.wave_zero_line),
            );

            // Waveform bars
            if self.settings.show_waveform {
                if let Some(wf) = &self.active_waveform {
                    let n = wf.peaks.len().max(1);
                    let step = rect.width() / n as f32;
                    let half_h = rect.height() * 0.44;
                    for (i, &(mn, mx)) in wf.peaks.iter().enumerate() {
                        let norm_x = i as f32 / n as f32;
                        let in_sel = norm_x >= self.sel_start_norm && norm_x <= self.sel_end_norm;
                        let x = rect.left() + (i as f32 + 0.5) * step;
                        let y0 = mid_y - mx * half_h;
                        let y1 = mid_y - mn * half_h;
                        let col = if in_sel {
                            t.wave_bar_active
                        } else {
                            t.wave_bar
                        };
                        painter.line_segment(
                            [Pos2::new(x, y0), Pos2::new(x, y1.max(y0 + 1.0))],
                            Stroke::new(step.max(1.2), col),
                        );
                    }

                    // First transient subtle marker
                    if self.settings.start_from_first_transient && wf.first_transient_norm > 0.005 {
                        let tx = rect.left() + wf.first_transient_norm * rect.width();
                        painter.line_segment(
                            [Pos2::new(tx, rect.top()), Pos2::new(tx, rect.bottom())],
                            Stroke::new(1.0_f32, t.wave_transient),
                        );
                    }
                }
            }

            // Selection Region Highlight
            if self.sel_start_norm > 0.001 || self.sel_end_norm < 0.999 {
                let sx0 = rect.left() + self.sel_start_norm * rect.width();
                let sx1 = rect.left() + self.sel_end_norm * rect.width();
                let sel_rect =
                    Rect::from_min_max(Pos2::new(sx0, rect.top()), Pos2::new(sx1, rect.bottom()));
                painter.rect_filled(sel_rect, 0.0, t.wave_selection_fill);
                painter.line_segment(
                    [Pos2::new(sx0, rect.top()), Pos2::new(sx0, rect.bottom())],
                    Stroke::new(2.0_f32, t.accent),
                );
                painter.line_segment(
                    [Pos2::new(sx1, rect.top()), Pos2::new(sx1, rect.bottom())],
                    Stroke::new(2.0_f32, t.accent),
                );
            }

            // Playhead line
            let px = rect.left() + self.audio.current_playhead_norm.clamp(0.0, 1.0) * rect.width();
            painter.line_segment(
                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                Stroke::new(1.8_f32, t.wave_playhead),
            );

            // Waveform mouse interaction: click to seek, drag to select region, double-click to clear trim
            if response.double_clicked() {
                self.sel_start_norm = 0.0;
                self.sel_end_norm = 1.0;
            } else if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let norm = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    self.drag_anchor_norm = Some(norm);
                    self.sel_start_norm = norm;
                    self.sel_end_norm = (norm + 0.01).min(1.0);
                }
            } else if response.dragged() {
                if let (Some(anchor), Some(pos)) =
                    (self.drag_anchor_norm, response.interact_pointer_pos())
                {
                    let norm = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    let mut a = anchor.min(norm);
                    let mut b = anchor.max(norm);
                    if self.settings.auto_expand_zero_crossing {
                        if let Some(dec) = &self.active_decoded {
                            a = dec.snap_zero_crossing(a);
                            b = dec.snap_zero_crossing(b);
                        }
                    }
                    self.sel_start_norm = a;
                    self.sel_end_norm = b.max(a + 0.01).min(1.0);
                }
            } else if response.drag_stopped() {
                self.drag_anchor_norm = None;
                if self.settings.start_playing_on_waveform_click {
                    self.play_active_from(self.sel_start_norm);
                }
            } else if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let norm = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                    self.audio.current_playhead_norm = norm;
                    if self.settings.start_playing_on_waveform_click || self.audio.is_playing {
                        self.play_active_from(norm);
                    }
                }
            }
        }

        self.render_info_strip(ui, &item);
        self.render_transport_bar(ui, &item, now);
    }

    /// Waveform info strip: timecodes, format, filename, channel selector, display toggles.
    /// Height 24, margins (16,0,16,0), spacing 6.
    fn render_info_strip(&mut self, ui: &mut Ui, item: &SoundItem) {
        let t = self.tokens();
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), INFO_STRIP_H),
            Sense::hover(),
        );
        let inner = rect.shrink2(Vec2::new(16.0, 0.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let ui = &mut child;
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
        let dur = self
            .active_decoded
            .as_ref()
            .map(|d| d.duration_secs())
            .unwrap_or(item.duration_secs);
        let has_sel = self.sel_start_norm > 0.001 || self.sel_end_norm < 0.999;
        let play_t = self.audio.current_playhead_norm * dur;
        ui.label(
            RichText::new(format_clock(play_t))
                .size(FONT_BODY)
                .monospace()
                .color(t.text_bright),
        );
        let (dur_text, dur_col) = if has_sel {
            (
                format_clock((self.sel_end_norm - self.sel_start_norm) * dur),
                t.accent,
            )
        } else {
            (format_clock(dur), t.text_secondary)
        };
        ui.label(
            RichText::new(dur_text)
                .size(FONT_BODY)
                .monospace()
                .color(dur_col),
        );
        ui.label(
            RichText::new(format!(
                "{}|{}",
                item.sample_rate as f32 / 1000.0,
                item.bit_depth
            ))
            .size(FONT_SMALL)
            .color(t.text_muted),
        );
        ui.add(
            egui::Label::new(
                RichText::new(&item.name)
                    .size(FONT_BODY)
                    .color(t.text_primary),
            )
            .truncate(),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let compact_tip = "Toggle compact waveform";
            let mut compact = self.player_compact;
            if strip_toggle(ui, StripIcon::Compact, &mut compact, compact_tip, &t) {
                self.player_compact = compact;
            }
            strip_toggle(
                ui,
                StripIcon::Waveform,
                &mut self.settings.show_waveform,
                "Show waveform",
                &t,
            );
            strip_toggle(
                ui,
                StripIcon::Spectrogram,
                &mut self.settings.show_spectrogram,
                "Show spectrogram",
                &t,
            );
            if self.settings.show_channel_selector {
                ui.add_space(8.0);
                let chip_h = 18.0_f32;
                let font = FontId::proportional(FONT_SMALL);
                for mode in [
                    ChannelMode::SwapStereo,
                    ChannelMode::MonoSum,
                    ChannelMode::RightOnly,
                    ChannelMode::LeftOnly,
                    ChannelMode::Stereo,
                ] {
                    let active = self.channel_mode == mode;
                    let label = mode.label();
                    let galley = ui.painter().layout_no_wrap(
                        label.to_string(),
                        font.clone(),
                        Color32::WHITE,
                    );
                    let chip_w = (galley.size().x + 12.0).ceil().max(chip_h);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(chip_w, chip_h), Sense::click());
                    let (bg, stroke, fg) = if active {
                        (t.accent, Stroke::NONE, t.on_accent)
                    } else if resp.hovered() {
                        (
                            t.bg_hover,
                            Stroke::new(1.0_f32, t.border_strong),
                            t.text_primary,
                        )
                    } else {
                        (
                            t.bg_raised,
                            Stroke::new(1.0_f32, t.border),
                            t.text_secondary,
                        )
                    };
                    ui.painter().rect(
                        rect,
                        CornerRadius::from(RADIUS_PILL),
                        bg,
                        stroke,
                        egui::StrokeKind::Middle,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        font.clone(),
                        fg,
                    );
                    if resp.clicked() {
                        self.channel_mode = mode;
                    }
                    ui.add_space(4.0);
                }
            }
        });
    }

    /// Transport control bar: left controls and centred playback buttons.
    fn render_transport_bar(&mut self, ui: &mut Ui, item: &SoundItem, now: f64) {
        let t = self.tokens();
        let (bar, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), PLAYBAR_H), Sense::hover());
        let inner = bar.shrink2(Vec2::new(16.0, 2.0));
        let centre_w = 36.0 + 6.0 + 36.0 + 6.0 + 36.0;
        let centre = Rect::from_center_size(bar.center(), Vec2::new(centre_w, 36.0));
        let left = Rect::from_min_max(inner.min, Pos2::new(centre.left() - 12.0, inner.max.y));

        // Centre: rewind | play (circular, 36) | options
        let mut c = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(centre)
                .layout(Layout::left_to_right(Align::Center)),
        );
        c.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
        if icon_button(
            &mut c,
            SIZE_STRIP_BTN,
            PlayIcon::Rewind,
            ButtonStyle::Bare,
            "Rewind",
            &t,
        )
        .clicked()
        {
            self.audio.current_playhead_norm = self.sel_start_norm;
            if self.audio.is_playing {
                self.play_active_from(self.sel_start_norm);
            }
        }
        let play_icon = if self.audio.is_playing {
            PlayIcon::Pause
        } else {
            PlayIcon::Play
        };
        let play = icon_button(
            &mut c,
            Vec2::splat(36.0),
            play_icon,
            ButtonStyle::Round,
            "Play / Pause",
            &t,
        );
        if self.settings.loop_playback {
            let badge = Rect::from_min_size(
                play.rect.right_bottom() - Vec2::splat(8.0),
                Vec2::splat(8.0),
            );
            paint_loop_badge(c.painter(), badge, &t);
        }
        if play.clicked() {
            self.toggle_play_pause();
        }
        play.context_menu(|ui| {
            Self::menu_item_visuals(ui, &t);
            Self::menu_checkbox(ui, &mut self.settings.loop_playback, "Loop");
            Self::menu_checkbox(ui, &mut self.reverse_playback, "Reverse");
        });
        let opts = icon_button(
            &mut c,
            SIZE_STRIP_BTN,
            PlayIcon::Options,
            ButtonStyle::Bare,
            "Options",
            &t,
        );
        let opts_id = Id::new("player_options_popup");
        if opts.clicked() {
            egui::Popup::toggle_id(c.ctx(), opts_id);
        }
        egui::Popup::from_response(&opts)
            .id(opts_id)
            // Default is "always open"; follow the toggle state kept in egui memory instead.
            .open_memory(None)
            .align(egui::RectAlign::TOP_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(160.0);
                Self::menu_item_visuals(ui, &t);
                Self::menu_checkbox(ui, &mut self.settings.loop_playback, "Loop");
                Self::menu_checkbox(ui, &mut self.reverse_playback, "Reverse");
                ui.separator();
                if ui.button("Export WAV").clicked() {
                    self.export_active_sound(now);
                    egui::Popup::close_id(ui.ctx(), opts_id);
                }
                // No collections yet: grey the entry out instead of opening an empty submenu.
                ui.add_enabled_ui(!self.collections.is_empty(), |ui| {
                    menu_submenu(ui, "Add to collection", |ui| {
                        Self::menu_item_visuals(ui, &t);
                        let mut changed = false;
                        for col in &mut self.collections {
                            let mut checked = col.sound_ids.contains(&item.id);
                            if Self::menu_checkbox(ui, &mut checked, &col.name).changed() {
                                if checked {
                                    col.sound_ids.push(item.id.clone());
                                } else {
                                    col.sound_ids.retain(|x| x != &item.id);
                                }
                                changed = true;
                            }
                        }
                        if changed {
                            self.save_state();
                        }
                    });
                });
            });

        // Left: Find Similar, pitch, gain
        let mut l = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left)
                .layout(Layout::left_to_right(Align::Center)),
        );
        l.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
        icon_button(
            &mut l,
            SIZE_STRIP_BTN,
            PlayIcon::FindSimilar,
            ButtonStyle::Disabled,
            "Find Similar (not available yet)",
            &t,
        );
        l.label(
            RichText::new("Pitch")
                .size(FONT_SMALL)
                .color(t.text_secondary),
        );
        l.add(
            egui::Slider::new(&mut self.pitch_semitones, -24.0..=24.0)
                .fixed_decimals(1)
                .suffix(" st"),
        );
        l.label(
            RichText::new("Gain")
                .size(FONT_SMALL)
                .color(t.text_secondary),
        );
        l.add(
            egui::Slider::new(&mut self.gain_db, -24.0..=12.0)
                .fixed_decimals(1)
                .suffix(" dB"),
        );
    }

    fn render_settings_view(&mut self, ui: &mut Ui, section: SettingsSection, now: f64) {
        let t = self.tokens();
        // Centered Settings layout.
        ui.vertical_centered(|ui| {
            Frame::new()
                .fill(t.bg_raised)
                .corner_radius(CornerRadius::from(RADIUS_LG))
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.set_width(240.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("🔍").color(t.text_muted).size(FONT_BODY));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings_filter)
                                .hint_text("Find")
                                .frame(false)
                                .desired_width(200.0),
                        );
                    });
                });
            // Dropdown: fuzzy-matched rows; picking one jumps to its section and row.
            let suggestions = setting_suggestions(&self.settings_filter, 6);
            if !suggestions.is_empty() {
                ui.add_space(4.0);
                Frame::new()
                    .fill(t.bg_raised)
                    .corner_radius(CornerRadius::from(RADIUS_LG))
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.set_width(240.0);
                        for (sec, label) in suggestions {
                            if sidebar_row(ui, label, false, SidebarIcon::None, &t) {
                                let start = ui.input(|i| i.time);
                                ui.ctx().data_mut(|d| {
                                    d.insert_temp(
                                        Id::new(SETTINGS_FOCUS_ID),
                                        (label.to_string(), start, false),
                                    )
                                });
                                self.settings_filter.clear();
                                self.navigate_current_tab(ViewKind::Settings(sec), "Settings");
                            }
                        }
                    });
            }
        });

        ui.add_space(16.0);
        let filter = self.settings_filter.trim().to_ascii_lowercase();
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(SETTINGS_FIND_ID), filter.clone()));

        egui::ScrollArea::vertical().show(ui, |ui| {
            let max_w = 620.0;
            ui.vertical_centered(|ui| {
                ui.set_max_width(max_w);
                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                    if section_shown(SettingsSection::Appearance, section, &filter) {
                        settings_header(ui, "Appearance / Themes", &t);
                        setting_row(ui, "Select Theme", &t, |ui| {
                            let mut next_theme = self.settings.theme;
                            egui::ComboBox::from_id_salt("theme_select_combo")
                                .selected_text(self.settings.theme.label())
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for theme in AppTheme::ALL {
                                        if ui
                                            .selectable_label(
                                                self.settings.theme == theme,
                                                theme.label(),
                                            )
                                            .clicked()
                                        {
                                            next_theme = theme;
                                        }
                                    }
                                });
                            if next_theme != self.settings.theme {
                                self.settings.theme = next_theme;
                                apply_theme_visuals(ui.ctx(), next_theme);
                                self.applied_theme = Some(next_theme);
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Theme palette", &t, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (col, tip) in [
                                    (t.bg_main, "Background"),
                                    (t.bg_surface, "Surface"),
                                    (t.bg_raised, "Raised"),
                                    (t.row_selected_bg, "Selection"),
                                    (t.accent, "Accent"),
                                    (t.wave_bar_active, "Waveform"),
                                ] {
                                    let (r, resp) = ui.allocate_exact_size(
                                        Vec2::new(22.0, 16.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(r, CornerRadius::from(RADIUS), col);
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::from(RADIUS),
                                        Stroke::new(1.0_f32, t.border),
                                     egui::StrokeKind::Middle);
                                    resp.on_hover_text(tip);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        setting_row(ui, "Collection artwork", &t, |ui| {
                            let mut next_art = self.settings.collection_art_style;
                            egui::ComboBox::from_id_salt("collection_art_combo")
                                .selected_text(self.settings.collection_art_style.label())
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for style in CollectionArtStyle::ALL {
                                        if ui
                                            .selectable_label(
                                                self.settings.collection_art_style == style,
                                                style.label(),
                                            )
                                            .clicked()
                                        {
                                            next_art = style;
                                        }
                                    }
                                });
                            if next_art != self.settings.collection_art_style {
                                self.settings.collection_art_style = next_art;
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Artwork preview", &t, |ui| {
                            let art = self.settings.collection_art_style;
                            let ctx = ui.ctx().clone();
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for seed in [
                                    "UI & Menus",
                                    "Fight & Combat",
                                    "Magic & Fantasy",
                                    "Sci-Fi & Tech",
                                ] {
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                                    if let Some(tex) =
                                        self.avatar_cache.get_or_load(&ctx, art, seed)
                                    {
                                        egui::Image::new(&tex)
                                            .corner_radius(CornerRadius::from(RADIUS_MD))
                                            .paint_at(ui, r);
                                    }
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::from(RADIUS_MD),
                                        Stroke::new(1.0_f32, t.border),
                                     egui::StrokeKind::Middle);
                                    resp.on_hover_text(seed);
                                }
                            });
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Accessibility, section, &filter) {
                        settings_header(ui, "Accessibility", &t);
                        setting_row(ui, "File list font size", &t, |ui| {
                            // Equal-size segments with centred text, so the active block's
                            // padding is identical whichever option is selected.
                            ui.spacing_mut().item_spacing.x = SEG_GAP;
                            for (i, label) in ["Small", "Medium", "Large"].iter().enumerate() {
                                let active = self.settings.file_list_font_size as usize == i;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(SEG_W, SEG_H), Sense::click());
                                let fill = if active {
                                    t.accent
                                } else if resp.hovered() {
                                    t.bg_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(rect, CornerRadius::from(RADIUS), fill);
                                // egui centres on the font's line box, which sits ~1px low
                                // for this font; nudge up so the glyphs look centred.
                                ui.painter().text(
                                    rect.center() - Vec2::new(0.0, TEXT_OPTICAL_NUDGE_Y),
                                    egui::Align2::CENTER_CENTER,
                                    *label,
                                    FontId::proportional(FONT_BODY),
                                    if active {
                                        t.on_accent
                                    } else {
                                        t.text_secondary
                                    },
                                );
                                if resp.clicked() {
                                    self.settings.file_list_font_size = i as u8;
                                    self.save_state();
                                }
                            }
                        });
                        setting_row(ui, "File list grid lines", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.file_list_grid_lines, &t) {
                                self.save_state();
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::AudioDevice, section, &filter) {
                        settings_header(ui, "Audio Device", &t);
                        setting_row(ui, "Audio backend", &t, |ui| {
                            ui.label(
                                RichText::new(platform_audio_backend_name())
                                    .color(t.accent)
                                    .strong(),
                            );
                        });
                        setting_row(ui, "Output device", &t, |ui| {
                            let devices = self.audio.devices.clone();
                            egui::ComboBox::from_id_salt("cpal_device_combo")
                                .selected_text(&self.audio.device_name)
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for dev in devices {
                                        if ui
                                            .selectable_label(
                                                self.audio.device_name == dev.name,
                                                &dev.name,
                                            )
                                            .clicked()
                                        {
                                            self.audio.device_name = dev.name.clone();
                                            self.settings.selected_audio_device = Some(dev.name);
                                            self.save_state();
                                        }
                                    }
                                });
                        });
                        setting_row(ui, "Playback sample rate", &t, |ui| {
                            ui.label(RichText::new("Same as file").color(t.text_primary));
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Playback, section, &filter) {
                        settings_header(ui, "Audio Player", &t);
                        setting_row(ui, "Audio player toolbar position", &t, |ui| {
                            ui.label(RichText::new("Below waveform").color(t.text_primary));
                        });
                        setting_row(ui, "Autoplay", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.autoplay, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Start from first transient", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.start_from_first_transient, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Reset pitch slider on new file", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.reset_pitch_on_new_file, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Auto expand to zero crossing", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.auto_expand_zero_crossing, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Loop", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.loop_playback, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Start playing on click in waveform", &t, |ui| {
                            if pill_toggle(
                                ui,
                                &mut self.settings.start_playing_on_waveform_click,
                                &t,
                            ) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Play from last playhead position", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.play_from_last_playhead, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Autoplay next file", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.autoplay_next_file, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Delay autoplay", &t, |ui| {
                            ui.add(
                                egui::Slider::new(&mut self.settings.delay_autoplay_secs, 0.0..=2.0)
                                    .suffix("s")
                                    .fixed_decimals(2),
                            );
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Waveform, section, &filter) {
                        settings_header(ui, "Waveform", &t);
                        setting_row(ui, "Show waveform", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.show_waveform, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Show spectrogram", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.show_spectrogram, &t) {
                                self.save_state();
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::ChannelSelector, section, &filter) {
                        settings_header(ui, "Channel Selector", &t);
                        setting_row(ui, "Show channel selector", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.show_channel_selector, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Reset channel selector on new file", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.reset_channel_on_new_file, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Route left channel to", &t, |ui| {
                            if route_combo(ui, "route_left_combo", &mut self.settings.channel_routing.left) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Route right channel to", &t, |ui| {
                            if route_combo(ui, "route_right_combo", &mut self.settings.channel_routing.right) {
                                self.save_state();
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Search, section, &filter) {
                        settings_header(ui, "Search", &t);
                        setting_row(ui, "Default search mode", &t, |ui| {
                            let mut next = self.settings.search_mode;
                            egui::ComboBox::from_id_salt("search_mode_combo")
                                .selected_text(search_mode_label(next))
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for mode in [SearchMode::Balanced, SearchMode::Keywords] {
                                        ui.selectable_value(&mut next, mode, search_mode_label(mode));
                                    }
                                });
                            if next != self.settings.search_mode {
                                self.settings.search_mode = next;
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Search in", &t, |ui| {
                            let mut next = self.settings.search_in;
                            egui::ComboBox::from_id_salt("search_in_combo")
                                .selected_text(next.label())
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for scope in SearchIn::ALL {
                                        ui.selectable_value(&mut next, scope, scope.label());
                                    }
                                });
                            if next != self.settings.search_in {
                                self.settings.search_in = next;
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Search bar size", &t, |ui| {
                            let mut w = self.settings.search_bar_size;
                            let name = match w.round() as i32 {
                                420 => "Normal",
                                510 => "Large",
                                600 => "Extra large",
                                _ => "Custom",
                            };
                            egui::ComboBox::from_id_salt("search_bar_size_combo")
                                .selected_text(name)
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for (label, size) in
                                        [("Normal", 420.0), ("Large", 510.0), ("Extra large", 600.0)]
                                    {
                                        ui.selectable_value(&mut w, size, label);
                                    }
                                });
                            if w != self.settings.search_bar_size {
                                self.settings.search_bar_size = w;
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Thesaurus", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.thesaurus, &t) {
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Smart sort", &t, |ui| {
                            if pill_toggle(ui, &mut self.settings.smart_sort, &t) {
                                self.save_state();
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Operation, section, &filter) {
                        settings_header(ui, "Operation", &t);
                        setting_row(ui, "Window always on top", &t, |ui| {
                            let mut on = self.always_on_top;
                            if pill_toggle(ui, &mut on, &t) {
                                self.toggle_always_on_top(ui.ctx());
                            }
                        });
                        setting_row(ui, "Restore tabs on login", &t, |ui| {
                            let mut next = self.settings.restore_tabs;
                            egui::ComboBox::from_id_salt("restore_tabs_combo")
                                .selected_text(next.label())
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    ui.visuals_mut().selection.stroke =
                                        Stroke::new(1.0_f32, t.accent);
                                    for mode in RestoreTabsMode::ALL {
                                        if ui.selectable_label(next == mode, mode.label()).clicked()
                                        {
                                            next = mode;
                                        }
                                    }
                                });
                            if next != self.settings.restore_tabs {
                                self.settings.restore_tabs = next;
                                self.save_state();
                            }
                        });
                        setting_row(ui, "Tab groups", &t, |ui| {
                            if ui.button("Manage tab groups…").clicked() {
                                self.manage_groups_open = true;
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Export, section, &filter) {
                        settings_header(ui, "Export", &t);
                        setting_row(ui, "Gain adjustment", &t, |ui| {
                            egui::ComboBox::from_id_salt("export_gain_combo")
                                .selected_text(self.settings.export_gain_mode.label())
                                .show_ui(ui, |ui| {
                                    for mode in [
                                        ExportGainMode::Off,
                                        ExportGainMode::NormalizeMinus1dB,
                                        ExportGainMode::Normalize0dB,
                                        ExportGainMode::ApplyPlayerGain,
                                    ] {
                                        ui.selectable_value(
                                            &mut self.settings.export_gain_mode,
                                            mode,
                                            mode.label(),
                                        );
                                    }
                                });
                        });
                        setting_row(ui, "Prefix filename", &t, |ui| {
                            pill_toggle(ui, &mut self.settings.export_prefix_enabled, &t);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings.export_prefix)
                                    .desired_width(120.0),
                            );
                        });
                        setting_row(ui, "Suffix filename", &t, |ui| {
                            pill_toggle(ui, &mut self.settings.export_suffix_enabled, &t);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.settings.export_suffix)
                                    .desired_width(120.0),
                            );
                        });
                        setting_row(ui, "Replace spaces with underscore", &t, |ui| {
                            pill_toggle(ui, &mut self.settings.export_replace_spaces, &t);
                        });
                        setting_row(ui, "Force UCS naming on export", &t, |ui| {
                            pill_toggle(ui, &mut self.settings.force_ucs_naming, &t);
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Plugins, section, &filter) {
                        settings_header(ui, "Plugin Host (CLAP / VST3 / Audio Units)", &t);
                        ui.label(
                            RichText::new(format!(
                                "Discovered {} audio plugins in standard system paths.",
                                self.audio.plugins.len()
                            ))
                            .color(t.text_secondary),
                        );
                        ui.add_space(6.0);
                        for plug in &mut self.audio.plugins {
                            ui.horizontal(|ui| {
                                pill_toggle(ui, &mut plug.enabled, &t);
                                ui.label(
                                    RichText::new(format!("[{}] {}", plug.format.label(), plug.name))
                                        .color(t.text_primary)
                                        .size(FONT_BODY),
                                );
                            });
                        }
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::LocalDatabase, section, &filter) {
                        settings_header(ui, "Local Database", &t);
                        ui.label(
                            RichText::new(format!(
                                "Indexed sounds: {} ({} local folders added)",
                                self.sounds.len(),
                                self.local_folders.len()
                            ))
                            .color(t.text_secondary),
                        );
                        if !self.removed_ids.is_empty()
                            && ui
                                .button(format!(
                                    "Restore {} removed sound(s)",
                                    self.removed_ids.len()
                                ))
                                .clicked()
                        {
                            self.removed_ids.clear();
                            self.save_state();
                        }
                        let mut remove_idx = None;
                        egui::Grid::new("local_folders_grid")
                            .num_columns(2)
                            .spacing([24.0, 6.0])
                            .show(ui, |ui| {
                                for (i, f) in self.local_folders.iter().enumerate() {
                                    ui.label(
                                        RichText::new(f.display().to_string())
                                            .color(t.text_primary),
                                    );
                                    if ui.small_button("Remove").clicked() {
                                        remove_idx = Some(i);
                                    }
                                    ui.end_row();
                                }
                            });
                        if let Some(i) = remove_idx {
                            self.remove_local_folder(i, now);
                        }
                        ui.add_space(8.0);
                        if accent_button(ui, &t, "Add Local Folder") {
                            self.add_local_folder_dialog(now);
                        }
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Columns, section, &filter) {
                        settings_header(ui, "Columns", &t);
                        egui::Grid::new("columns_grid")
                            .num_columns(3)
                            .spacing([28.0, 10.0])
                            .show(ui, |ui| {
                                for (i, col) in FileColumn::ALL.iter().enumerate() {
                                    let mut on = self.settings.columns.has(*col);
                                    col_toggle(ui, col.label(), &mut on, &t);
                                    self.settings.columns.set(*col, on);
                                    if i % 3 == 2 {
                                        ui.end_row();
                                    }
                                }
                            });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Ucs, section, &filter) {
                        settings_header(ui, "Universal Category System (UCS)", &t);
                        ui.label(
                            RichText::new("SFXCraft supports UCS v8.2.1 category codes on built-in and exported files.")
                                .color(t.text_secondary),
                        );
                        setting_row(ui, "Force UCS naming structure on export", &t, |ui| {
                            pill_toggle(ui, &mut self.settings.force_ucs_naming, &t);
                        });
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Update, section, &filter) {
                        settings_header(ui, "Update", &t);
                        ui.label(
                            RichText::new(format!("SFXCraft version: {}", env!("CARGO_PKG_VERSION")))
                                .size(FONT_H2)
                                .color(t.text_secondary),
                        );
                        ui.add_space(6.0);
                        if accent_button(ui, &t, "Check for Updates") {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
                        }
                        ui.add_space(18.0);
                    }

                    if section_shown(SettingsSection::Reset, section, &filter) {
                        settings_header(ui, "Reset Settings", &t);
                        ui.label(
                            RichText::new(
                                "Reset all SFXCraft settings on this computer. Stars, collections and local folders are kept.",
                            )
                            .size(FONT_H2)
                            .color(t.text_secondary),
                        );
                        ui.add_space(6.0);
                        if accent_button(ui, &t, "Reset Settings") {
                            self.show_reset_confirm = true;
                        }
                        ui.add_space(18.0);
                    }

                    if !filter.is_empty()
                        && !ALL_SETTINGS_SECTIONS
                            .iter()
                            .any(|&s| section_shown(s, section, &filter))
                    {
                        ui.label(
                            RichText::new(format!(
                                "No settings matching \"{}\".",
                                self.settings_filter.trim()
                            ))
                            .size(FONT_H2)
                            .color(t.text_muted),
                        );
                    }
                });
            });
        });
    }

    fn render_about_modal(&mut self, ctx: &egui::Context, now: f64) {
        let t = self.tokens();
        let mut open = true;
        modal_window("About SFXCraft")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(MODAL_W);
                ui.label(
                    RichText::new("SFXCraft")
                        .size(FONT_TITLE)
                        .color(t.text_bright),
                );
                ui.label(RichText::new("Desktop sound effects browser").color(t.text_muted));
                ui.add_space(8.0);
                for line in diagnostics_text().lines() {
                    ui.label(RichText::new(line).size(FONT_BODY).color(t.text_primary));
                }
                ui.add_space(12.0);
                let (copy, close) = modal_actions(ui, &t, "Copy diagnostics", "Close");
                if copy {
                    ui.ctx().copy_text(diagnostics_text());
                    self.set_toast("Diagnostics copied".to_string(), now);
                }
                if close {
                    self.show_about_modal = false;
                }
            });
        if !open {
            self.show_about_modal = false;
        }
    }

    fn render_new_collection_modal(&mut self, ctx: &egui::Context, now: f64) {
        let t = self.tokens();
        let palette: [[u8; 3]; 6] = [
            [242, 128, 92],
            [78, 214, 102],
            [86, 178, 246],
            [188, 114, 248],
            [246, 200, 74],
            [242, 92, 146],
        ];
        modal_window("New Collection")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(MODAL_W);
                ui.label("Collection name:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_collection_name)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.label("Color:");
                ui.horizontal(|ui| {
                    for (idx, col) in palette.iter().enumerate() {
                        let c = Color32::from_rgb(col[0], col[1], col[2]);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 10.0, c);
                        if idx == self.new_collection_color_idx {
                            ui.painter().circle_stroke(
                                r.center(),
                                11.5,
                                Stroke::new(2.0_f32, t.text_bright),
                            );
                        }
                        if resp.clicked() {
                            self.new_collection_color_idx = idx;
                        }
                    }
                });
                ui.add_space(12.0);
                let (modal_ok, modal_cancel) = modal_actions(ui, &t, "Create", "Cancel");
                if modal_ok {
                    let name = self.new_collection_name.trim().to_string();
                    if !name.is_empty() {
                        let id = format!("col_{}", self.collections.len() + 1);
                        self.collections.push(UserCollection {
                            id,
                            name: name.clone(),
                            color: palette[self.new_collection_color_idx],
                            sound_ids: Vec::new(),
                        });
                        self.collections_open = true;
                        self.new_collection_name.clear();
                        self.show_new_collection_modal = false;
                        self.save_state();
                        self.set_toast(format!("Created collection '{}'", name), now);
                    }
                }
                if modal_cancel {
                    self.show_new_collection_modal = false;
                }
            });
    }
}

#[derive(Clone, Copy)]
enum SidebarIcon {
    None,
    Star,
    Dot(Color32),
    Folder,
    /// Expand progress `0.0` (`>`) to `1.0` (`v`), smoothly rotated.
    Chevron(f32),
}

/// Crisp 5-point outline star centered on `c` for the Starred sidebar row.
fn paint_sidebar_star(p: &egui::Painter, c: Pos2, col: Color32) {
    let outer = 5.2_f32;
    let inner = 2.2_f32;
    let pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { outer } else { inner };
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0;
            Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin())
        })
        .collect();
    p.add(Shape::closed_line(pts, Stroke::new(1.25_f32, col)));
}

/// Crisp vector chevron matching `aw-chev` in the website, smoothly rotated from `>` (0.0) to `v` (1.0).
fn paint_sidebar_chevron(p: &egui::Painter, c: Pos2, open_t: f32, col: Color32) {
    let angle = open_t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    let (sin, cos) = angle.sin_cos();
    let rot = |dx: f32, dy: f32| Pos2::new(c.x + dx * cos - dy * sin, c.y + dx * sin + dy * cos);
    let st = Stroke::new(1.5_f32, col);
    let a = rot(-1.8, -3.5);
    let b = rot(1.8, 0.0);
    let d = rot(-1.8, 3.5);
    p.line_segment([a, b], st);
    p.line_segment([b, d], st);
}

/// 14x24 clickable chevron aligned to the 24px sidebar row center-line.
fn sidebar_chevron_button(ui: &mut Ui, open_t: f32, t: &UiTokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(14.0, 24.0), Sense::click());
    if resp.has_focus() {
        paint_focus_ring(ui, rect, RADIUS_SM, t);
    }
    let col = if resp.hovered() {
        t.text_bright
    } else {
        t.text_muted
    };
    paint_sidebar_chevron(ui.painter(), rect.center(), open_t, col);
    resp.clicked()
}

/// Crisp vector folder silhouette matching the website's `Icon.astro` folder path.
fn paint_folder_icon(p: &egui::Painter, center: Pos2, col: Color32) {
    let x0 = center.x - 6.0;
    let y0 = center.y - 4.5;
    let pts = vec![
        Pos2::new(x0, y0 + 1.5),
        Pos2::new(x0 + 1.0, y0),
        Pos2::new(x0 + 4.5, y0),
        Pos2::new(x0 + 6.0, y0 + 1.8),
        Pos2::new(x0 + 11.2, y0 + 1.8),
        Pos2::new(x0 + 12.0, y0 + 2.8),
        Pos2::new(x0 + 12.0, y0 + 8.5),
        Pos2::new(x0 + 11.0, y0 + 9.5),
        Pos2::new(x0 + 1.0, y0 + 9.5),
        Pos2::new(x0, y0 + 8.5),
    ];
    p.add(Shape::closed_line(pts, Stroke::new(1.25_f32, col)));
}

/// Cleanly themed 14x14 rounded-square checkbox centered inside a 24px row slot.
fn themed_checkbox(ui: &mut Ui, checked: &mut bool, t: &UiTokens) -> egui::Response {
    let (slot, resp) = ui.allocate_exact_size(Vec2::new(16.0, 24.0), Sense::click());
    if resp.clicked() {
        *checked = !*checked;
    }
    let rect = Rect::from_center_size(slot.center(), Vec2::splat(14.0));
    let p = ui.painter();
    let r = CornerRadius::from(RADIUS_SM);
    if *checked {
        let fill = if resp.hovered() {
            t.accent_hover
        } else {
            t.accent
        };
        p.rect_filled(rect, r, fill);
        let c = rect.center();
        let st = Stroke::new(1.7_f32, t.on_accent);
        p.line_segment(
            [
                Pos2::new(c.x - 3.3, c.y + 0.2),
                Pos2::new(c.x - 0.8, c.y + 2.8),
            ],
            st,
        );
        p.line_segment(
            [
                Pos2::new(c.x - 0.8, c.y + 2.8),
                Pos2::new(c.x + 3.6, c.y - 2.4),
            ],
            st,
        );
    } else {
        let fill = if resp.hovered() {
            t.bg_hover
        } else {
            t.bg_raised
        };
        p.rect_filled(rect, r, fill);
        let border = if resp.hovered() {
            t.text_secondary
        } else {
            t.border_strong
        };
        p.rect_stroke(
            rect,
            r,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Middle,
        );
    }
    resp
}

/// Themed checkbox paired with a clickable label and optional hover tooltip.
fn themed_checkbox_row(ui: &mut Ui, checked: &mut bool, label: &str, tooltip: &str, t: &UiTokens) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let box_resp = themed_checkbox(ui, checked, t);
        let lbl_resp = ui.add(
            egui::Label::new(RichText::new(label).size(FONT_BODY).color(t.text_primary))
                .sense(Sense::click()),
        );
        if lbl_resp.clicked() {
            *checked = !*checked;
        }
        if !tooltip.is_empty() {
            box_resp.on_hover_text(tooltip);
            lbl_resp.on_hover_text(tooltip);
        }
    });
}

fn append_unique_tag(tags: &mut Vec<String>, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    if !tags.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
        tags.push(trimmed.to_string());
    }
}

/// Commit any non-empty pending draft text into the comma-separated tag list.
fn commit_tag_draft(csv: &mut String, draft: &mut String) {
    if draft.trim().is_empty() {
        draft.clear();
        return;
    }
    let mut tags: Vec<String> = csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for part in draft.split(',') {
        append_unique_tag(&mut tags, part);
    }
    *csv = tags.join(", ");
    draft.clear();
}

/// Token-styled inline tag/pip input backed by a comma-separated string.
/// Typing `,` or pressing `Enter` converts the draft into a removable badge; `Backspace`
/// on an empty draft removes the last badge.
fn render_tag_input(
    ui: &mut Ui,
    id: Id,
    csv: &mut String,
    draft: &mut String,
    hint: &str,
    width: f32,
    t: &UiTokens,
) {
    let input_id = id.with("edit");
    let focused = ui.memory(|m| m.has_focus(input_id));
    let mut tags: Vec<String> = csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let mut dirty = false;
    let draft_was_empty = draft.is_empty();

    let border_col = if focused { t.focus_ring } else { t.border };
    let frame_resp = Frame::new()
        .fill(t.bg_surface)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(CornerRadius::from(RADIUS))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_min_width((width - 12.0).max(80.0));
            ui.set_max_width((width - 12.0).max(80.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let mut remove_idx: Option<usize> = None;
                for (idx, tag) in tags.iter().enumerate() {
                    Frame::new()
                        .fill(t.bg_raised)
                        .stroke(Stroke::new(1.0_f32, t.border))
                        .corner_radius(CornerRadius::from(RADIUS_SM))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(RichText::new(tag).size(FONT_BODY).color(t.text_primary));
                                let (xr, xresp) =
                                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::click());
                                let xcol = if xresp.hovered() {
                                    t.text_bright
                                } else {
                                    t.text_muted
                                };
                                let c = xr.center();
                                let d = 2.8;
                                ui.painter().line_segment(
                                    [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                                    Stroke::new(1.3_f32, xcol),
                                );
                                ui.painter().line_segment(
                                    [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                                    Stroke::new(1.3_f32, xcol),
                                );
                                if xresp.clicked() {
                                    remove_idx = Some(idx);
                                }
                            });
                        });
                }
                if let Some(idx) = remove_idx {
                    tags.remove(idx);
                    dirty = true;
                }

                let edit_hint = if tags.is_empty() { hint } else { "Add..." };
                let edit_w = if tags.is_empty() {
                    (width - 20.0).max(120.0)
                } else {
                    64.0
                };
                let edit_resp = ui.add(
                    egui::TextEdit::singleline(draft)
                        .id(input_id)
                        .frame(false)
                        .hint_text(RichText::new(edit_hint).size(FONT_BODY).color(t.text_muted))
                        .font(FontId::proportional(FONT_BODY))
                        .desired_width(edit_w),
                );

                // Auto-populate badges when a comma is typed or pasted.
                if draft.contains(',') {
                    let trailing_comma = draft.ends_with(',');
                    let parts: Vec<String> = draft.split(',').map(|s| s.to_string()).collect();
                    let commit_count = if trailing_comma {
                        parts.len()
                    } else {
                        parts.len().saturating_sub(1)
                    };
                    for part in &parts[..commit_count] {
                        append_unique_tag(&mut tags, part);
                    }
                    *draft = if trailing_comma {
                        String::new()
                    } else {
                        parts.last().cloned().unwrap_or_default()
                    };
                    dirty = true;
                    edit_resp.request_focus();
                }

                // Enter commits the current draft into a badge and keeps focus for the next tag.
                if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    if !draft.trim().is_empty() {
                        append_unique_tag(&mut tags, draft);
                        draft.clear();
                        dirty = true;
                    }
                    edit_resp.request_focus();
                } else if edit_resp.lost_focus() && !draft.trim().is_empty() {
                    append_unique_tag(&mut tags, draft);
                    draft.clear();
                    dirty = true;
                }

                // Backspace on an empty draft removes the last badge.
                if edit_resp.has_focus()
                    && draft_was_empty
                    && draft.is_empty()
                    && ui.input(|i| i.key_pressed(Key::Backspace))
                    && !tags.is_empty()
                {
                    tags.pop();
                    dirty = true;
                }
            });
        });

    if frame_resp.response.interact(Sense::click()).clicked() {
        ui.memory_mut(|m| m.request_focus(input_id));
    }

    if dirty {
        *csv = tags.join(", ");
    }
}

/// Right-aligned modal action row: primary (accent) at the far right, secondary to its left.
/// Returns `(primary_clicked, secondary_clicked)`.
const LICENSE_URL: &str = "https://github.com/Juris-S/SFXCraft/blob/main/LICENSE";
/// Keyboard Shortcuts modal rows: (keys, action).
const SHORTCUTS: &[(&str, &str)] = &[
    ("Space", "Play / pause"),
    ("Up / Down", "Browse sounds"),
    ("S or F", "Star / flag selected"),
    ("L", "Toggle loop"),
    ("R", "Toggle reverse playback"),
    ("1 - 5", "Play MIDI notes"),
    ("Ctrl+F", "Focus search"),
    ("Ctrl+E", "Rename selected"),
    ("Ctrl+L", "Shuffle list"),
    ("Ctrl+Shift+R", "Reveal in folder"),
    ("Ctrl+Shift+F", "Browse folder"),
    ("Backspace", "Remove selected"),
    ("Ctrl+T / Ctrl+W", "New / close tab"),
    ("Ctrl+Tab", "Next tab (Shift: previous)"),
    ("Ctrl+1 - 9", "Choose tab"),
    ("F5", "Reload tab"),
    ("Ctrl+Shift+T", "Always on top"),
];
const RELEASES_URL: &str = "https://github.com/Juris-S/SFXCraft/releases";
const ISSUES_URL: &str = "https://github.com/Juris-S/SFXCraft/issues/new/choose";
const SUPPORT_URL: &str = "mailto:support@sfxcraft.co.uk";

/// Version and platform details for bug reports. Contains no paths or personal data.
fn diagnostics_text() -> String {
    format!(
        "Version: {}\nCommit: {}\nPlatform: {} ({})",
        env!("CARGO_PKG_VERSION"),
        env!("SFXCRAFT_GIT_HASH"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

fn modal_actions(ui: &mut Ui, t: &UiTokens, primary: &str, secondary: &str) -> (bool, bool) {
    let size = Vec2::new(MODAL_BTN_W, MODAL_BTN_H);
    let mut out = (false, false);
    // Bound the row's height: a bare right_to_left layout claims all remaining vertical space.
    let row = Vec2::new(ui.available_width(), MODAL_BTN_H);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        let p = egui::Button::new(RichText::new(primary).size(FONT_BODY).color(t.on_accent))
            .fill(t.accent)
            .corner_radius(CornerRadius::from(RADIUS))
            .min_size(size);
        out.0 = ui.add(p).clicked();
        let s = egui::Button::new(RichText::new(secondary).size(FONT_BODY))
            .corner_radius(CornerRadius::from(RADIUS))
            .min_size(size);
        out.1 = ui.add(s).clicked();
    });
    out
}

/// Shared "Open in Explorer" / "Copy path" entries for folder rows.
fn sidebar_path_menu(ui: &mut Ui, dir: &std::path::Path) {
    if ui.button("Open in Explorer").clicked() {
        ui.close();
        #[cfg(not(target_arch = "wasm32"))]
        {
            #[cfg(windows)]
            let opener = "explorer";
            #[cfg(not(windows))]
            let opener = "xdg-open";
            let _ = std::process::Command::new(opener).arg(dir).spawn();
        }
    }
    if ui.button("Copy path").clicked() {
        ui.close();
        ui.ctx().copy_text(dir.display().to_string());
    }
}

fn sidebar_row(ui: &mut Ui, label: &str, selected: bool, icon: SidebarIcon, t: &UiTokens) -> bool {
    sidebar_row_resp(ui, label, selected, icon, t).clicked()
}

fn sidebar_row_resp(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    icon: SidebarIcon,
    t: &UiTokens,
) -> egui::Response {
    let width = ui.available_width().max(24.0);
    let desired = Vec2::new(width, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if selected {
        ui.painter().rect_filled(rect, RADIUS, t.bg_pill_active);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, RADIUS, t.row_hover_bg);
    }
    if resp.has_focus() {
        paint_focus_ring(ui, rect.shrink(1.0), RADIUS, t);
    }
    let mut x = rect.left() + 8.0;
    match icon {
        SidebarIcon::None => {}
        SidebarIcon::Star => {
            let icon_col = if selected || resp.hovered() {
                t.text_bright
            } else {
                t.text_muted
            };
            paint_sidebar_star(ui.painter(), Pos2::new(x + 4.0, rect.center().y), icon_col);
            x += 16.0;
        }
        SidebarIcon::Dot(c) => {
            ui.painter()
                .circle_filled(Pos2::new(x + 4.0, rect.center().y), 4.5, c);
            x += 16.0;
        }
        SidebarIcon::Folder => {
            let icon_col = if selected { t.accent } else { t.text_muted };
            paint_folder_icon(ui.painter(), Pos2::new(x + 6.0, rect.center().y), icon_col);
            x += 19.0;
        }
        SidebarIcon::Chevron(open_t) => {
            let icon_col = if selected || resp.hovered() {
                t.text_bright
            } else {
                t.text_muted
            };
            paint_sidebar_chevron(
                ui.painter(),
                Pos2::new(x + 4.0, rect.center().y),
                open_t,
                icon_col,
            );
            x += 16.0;
        }
    }
    let text_col = if selected {
        t.text_bright
    } else {
        t.text_primary
    };
    let max_text_w = (rect.right() - x - 8.0).max(10.0);
    let font = FontId::proportional(12.5);
    let full_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font.clone(), text_col)
            .size()
            .x
    });
    let truncated = full_w > max_text_w + 0.5;
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font, text_col);
    job.wrap.max_width = max_text_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = ui.fonts(|f| f.layout_job(job));
    // Optically center the font's cap-height on the row midline so Segoe UI's extra top
    // leading doesn't push labels below their accompanying vector icons.
    let cap_bounds = ui
        .fonts(|f| f.layout_no_wrap("H".to_string(), FontId::proportional(12.5), text_col))
        .mesh_bounds;
    let text_y = if cap_bounds.is_finite() {
        (rect.center().y - cap_bounds.center().y).round()
    } else {
        rect.center().y - galley.size().y / 2.0
    };
    let text_pos = Pos2::new(x, text_y);
    ui.painter()
        .with_clip_rect(rect)
        .galley(text_pos, galley, text_col);
    if truncated {
        resp.on_hover_text(label)
    } else {
        resp
    }
}

fn home_card(ui: &mut Ui, title: &str, icon: &str, badge_color: Color32, t: &UiTokens) -> bool {
    let size = SIZE_HOME_CARD;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if resp.hovered() {
        t.bg_hover
    } else {
        t.bg_surface
    };
    let p = ui.painter();
    p.rect_filled(rect, 8.0, bg);
    if resp.has_focus() {
        paint_focus_ring(ui, rect.shrink(1.0), 8.0, t);
    }

    let center = Pos2::new(rect.center().x, rect.top() + 78.0);
    if matches!(icon, "star" | "globe" | "wave_circle") {
        p.circle_filled(center, 54.0, badge_color);
    } else {
        let sq = Rect::from_center_size(center, Vec2::splat(106.0));
        p.rect_filled(sq, 10.0, badge_color);
    }

    let stroke = Stroke::new(2.0_f32, t.card_icon);
    match icon {
        "star" => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 26.0 } else { 11.0 };
                pts.push(Pos2::new(
                    center.x + r * ang.cos(),
                    center.y + r * ang.sin(),
                ));
            }
            p.add(Shape::closed_line(pts, stroke));
        }
        "globe" => {
            p.circle_stroke(center, 24.0, stroke);
            p.line_segment(
                [
                    Pos2::new(center.x - 22.0, center.y - 6.0),
                    Pos2::new(center.x + 22.0, center.y - 6.0),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - 22.0, center.y + 8.0),
                    Pos2::new(center.x + 22.0, center.y + 8.0),
                ],
                stroke,
            );
        }
        "wave_circle" => {
            p.circle_stroke(center, 24.0, stroke);
            for (dx, h) in [
                (-12.0, 6.0),
                (-6.0, 14.0),
                (0.0, 18.0),
                (6.0, 12.0),
                (12.0, 6.0),
            ] {
                p.line_segment(
                    [
                        Pos2::new(center.x + dx, center.y - h),
                        Pos2::new(center.x + dx, center.y + h),
                    ],
                    stroke,
                );
            }
        }
        "drive" => {
            let box_r =
                Rect::from_center_size(Pos2::new(center.x, center.y + 6.0), Vec2::new(44.0, 24.0));
            p.rect_stroke(box_r, 4.0, stroke, egui::StrokeKind::Middle);
            p.line_segment(
                [
                    Pos2::new(center.x - 16.0, center.y - 16.0),
                    Pos2::new(center.x + 16.0, center.y - 16.0),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x - 22.0, center.y - 4.0),
                    Pos2::new(center.x - 16.0, center.y - 16.0),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x + 22.0, center.y - 4.0),
                    Pos2::new(center.x + 16.0, center.y - 16.0),
                ],
                stroke,
            );
        }
        "folder_plus" => {
            let box_r = Rect::from_center_size(center, Vec2::new(42.0, 30.0));
            p.rect_stroke(box_r, 4.0, stroke, egui::StrokeKind::Middle);
            p.line_segment(
                [
                    Pos2::new(center.x - 8.0, center.y),
                    Pos2::new(center.x + 8.0, center.y),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(center.x, center.y - 8.0),
                    Pos2::new(center.x, center.y + 8.0),
                ],
                stroke,
            );
        }
        _ => {
            for dy in [-12.0, 0.0, 12.0] {
                p.line_segment(
                    [
                        Pos2::new(center.x - 18.0, center.y + dy),
                        Pos2::new(center.x + 18.0, center.y + dy),
                    ],
                    stroke,
                );
            }
            p.circle_filled(
                Pos2::new(center.x - 6.0, center.y - 12.0),
                4.0,
                Color32::WHITE,
            );
            p.circle_filled(Pos2::new(center.x + 8.0, center.y), 4.0, Color32::WHITE);
            p.circle_filled(
                Pos2::new(center.x - 2.0, center.y + 12.0),
                4.0,
                Color32::WHITE,
            );
        }
    }

    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 22.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        t.text_primary,
    );
    resp.clicked()
}

fn curated_card(
    ui: &mut Ui,
    c: &CuratedCollection,
    avatar: Option<&egui::TextureHandle>,
    t: &UiTokens,
) -> bool {
    let size = Vec2::new(164.0, 196.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        8.0,
        if resp.hovered() {
            t.bg_hover
        } else {
            t.bg_surface
        },
    );

    let center = Pos2::new(rect.center().x, rect.top() + 80.0);
    if let Some(tex) = avatar {
        let art_rect = Rect::from_center_size(center, Vec2::splat(116.0));
        egui::Image::new(tex)
            .corner_radius(CornerRadius::from(RADIUS_LG))
            .paint_at(ui, art_rect);
    } else {
        let ca = Color32::from_rgb(c.color_a[0], c.color_a[1], c.color_a[2]);
        let cb = Color32::from_rgb(c.color_b[0], c.color_b[1], c.color_b[2]);
        p.circle_filled(center, 54.0, cb);
        p.circle_filled(Pos2::new(center.x - 10.0, center.y - 12.0), 40.0, ca);
        p.circle_stroke(
            center,
            54.0,
            Stroke::new(1.0_f32, t.card_icon.gamma_multiply(28.0 / 255.0)),
        );
    }

    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 22.0),
        egui::Align2::LEFT_CENTER,
        c.name,
        FontId::proportional(13.0),
        t.text_primary,
    );
    resp.clicked()
}

fn collection_sphere_card(
    ui: &mut Ui,
    name: &str,
    color: Color32,
    count: usize,
    avatar: Option<&egui::TextureHandle>,
    t: &UiTokens,
) -> bool {
    let size = Vec2::new(168.0, 198.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        8.0,
        if resp.hovered() {
            t.bg_hover
        } else {
            t.bg_surface
        },
    );

    let center = Pos2::new(rect.center().x, rect.top() + 78.0);
    if let Some(tex) = avatar {
        let art_rect = Rect::from_center_size(center, Vec2::splat(116.0));
        egui::Image::new(tex)
            .corner_radius(CornerRadius::from(RADIUS_LG))
            .paint_at(ui, art_rect);
        let p = ui.painter();
        p.circle_filled(
            Pos2::new(rect.left() + 18.0, rect.bottom() - 26.0),
            4.0,
            color,
        );
        p.text(
            Pos2::new(rect.left() + 28.0, rect.bottom() - 26.0),
            egui::Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.0),
            t.text_primary,
        );
    } else {
        p.circle_filled(center, 54.0, color);
        p.circle_filled(
            Pos2::new(center.x - 14.0, center.y - 14.0),
            28.0,
            t.card_icon.gamma_multiply(48.0 / 255.0),
        );
        p.text(
            Pos2::new(rect.left() + 14.0, rect.bottom() - 26.0),
            egui::Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.0),
            t.text_primary,
        );
    }
    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 10.0),
        egui::Align2::LEFT_CENTER,
        format!("{} sounds", count),
        FontId::proportional(11.0),
        t.text_muted,
    );
    resp.clicked()
}

const ALL_SETTINGS_SECTIONS: [SettingsSection; 15] = [
    SettingsSection::Appearance,
    SettingsSection::Accessibility,
    SettingsSection::AudioDevice,
    SettingsSection::Playback,
    SettingsSection::Waveform,
    SettingsSection::ChannelSelector,
    SettingsSection::Search,
    SettingsSection::Operation,
    SettingsSection::Export,
    SettingsSection::Plugins,
    SettingsSection::LocalDatabase,
    SettingsSection::Columns,
    SettingsSection::Ucs,
    SettingsSection::Update,
    SettingsSection::Reset,
];

/// Search keywords per settings section: the section title plus its row labels.
/// The settings filter shows only sections whose keywords contain the query.
fn section_keywords(sec: SettingsSection) -> &'static [&'static str] {
    match sec {
        SettingsSection::Appearance => &[
            "appearance",
            "themes",
            "theme",
            "palette",
            "collection artwork",
        ],
        SettingsSection::Accessibility => &["accessibility", "file list font size", "grid lines"],
        SettingsSection::AudioDevice => {
            &["audio device", "backend", "output device", "sample rate"]
        }
        SettingsSection::Playback => &[
            "audio player",
            "playback",
            "autoplay",
            "transient",
            "pitch",
            "zero crossing",
            "loop",
            "playhead",
            "delay",
        ],
        SettingsSection::Waveform => &["waveform", "spectrogram"],
        SettingsSection::ChannelSelector => &["channel selector", "channel"],
        SettingsSection::Search => &[
            "search",
            "search mode",
            "search in",
            "search bar size",
            "thesaurus",
            "smart sort",
        ],
        SettingsSection::Operation => &["operation", "always on top", "restore tabs", "tab groups"],
        SettingsSection::Export => &[
            "export",
            "gain",
            "prefix",
            "suffix",
            "filename",
            "underscore",
            "ucs naming",
        ],
        SettingsSection::Plugins => &["plugin", "clap", "vst3", "audio units"],
        SettingsSection::LocalDatabase => &["local database", "folders", "indexed", "removed"],
        SettingsSection::Columns => &["columns", "column"],
        SettingsSection::Ucs => &["universal category system", "ucs", "category"],
        SettingsSection::Update => &["update", "version", "check for updates"],
        SettingsSection::Reset => &["reset", "reset settings", "defaults"],
    }
}

/// Without a filter only the sidebar-selected section shows; with one, every
/// section whose keywords match the query shows, in sidebar order.
fn section_shown(sec: SettingsSection, current: SettingsSection, filter: &str) -> bool {
    if filter.is_empty() {
        sec == current
    } else {
        section_keywords(sec).iter().any(|k| k.contains(filter))
    }
}

fn search_mode_label(mode: SearchMode) -> &'static str {
    match mode {
        SearchMode::NaturalLanguage => "Natural language",
        SearchMode::Balanced => "Balanced",
        SearchMode::Keywords => "Keywords",
    }
}

/// Accent-filled action button used on settings pages.
fn accent_button(ui: &mut Ui, t: &UiTokens, label: &str) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(16.0, 6.0);
        ui.add(
            egui::Button::new(RichText::new(label).color(t.on_accent))
                .fill(t.accent)
                .corner_radius(CornerRadius::from(RADIUS)),
        )
        .clicked()
    })
    .inner
}

fn settings_header(ui: &mut Ui, title: &str, t: &UiTokens) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(FONT_TITLE).color(t.text_primary));
        let rect = ui.available_rect_before_wrap();
        let y = rect.center().y + 4.0;
        ui.painter().line_segment(
            [Pos2::new(rect.left() + 4.0, y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, t.accent),
        );
    });
    ui.add_space(10.0);
}

/// Every `setting_row` label by section. Drives Find suggestions and row
/// filtering; `settings_row_table_covers_all_setting_rows` keeps it in sync.
const SETTING_ROWS: &[(SettingsSection, &str)] = &[
    (SettingsSection::Appearance, "Select Theme"),
    (SettingsSection::Appearance, "Theme palette"),
    (SettingsSection::Appearance, "Collection artwork"),
    (SettingsSection::Appearance, "Artwork preview"),
    (SettingsSection::Accessibility, "File list font size"),
    (SettingsSection::Accessibility, "File list grid lines"),
    (SettingsSection::AudioDevice, "Audio backend"),
    (SettingsSection::AudioDevice, "Output device"),
    (SettingsSection::AudioDevice, "Playback sample rate"),
    (SettingsSection::Playback, "Audio player toolbar position"),
    (SettingsSection::Playback, "Autoplay"),
    (SettingsSection::Playback, "Start from first transient"),
    (SettingsSection::Playback, "Reset pitch slider on new file"),
    (SettingsSection::Playback, "Auto expand to zero crossing"),
    (SettingsSection::Playback, "Loop"),
    (
        SettingsSection::Playback,
        "Start playing on click in waveform",
    ),
    (
        SettingsSection::Playback,
        "Play from last playhead position",
    ),
    (SettingsSection::Playback, "Autoplay next file"),
    (SettingsSection::Playback, "Delay autoplay"),
    (SettingsSection::Waveform, "Show waveform"),
    (SettingsSection::Waveform, "Show spectrogram"),
    (SettingsSection::ChannelSelector, "Show channel selector"),
    (SettingsSection::ChannelSelector, "Route left channel to"),
    (SettingsSection::ChannelSelector, "Route right channel to"),
    (
        SettingsSection::ChannelSelector,
        "Reset channel selector on new file",
    ),
    (SettingsSection::Search, "Default search mode"),
    (SettingsSection::Search, "Search in"),
    (SettingsSection::Search, "Search bar size"),
    (SettingsSection::Search, "Thesaurus"),
    (SettingsSection::Search, "Smart sort"),
    (SettingsSection::Operation, "Window always on top"),
    (SettingsSection::Operation, "Restore tabs on login"),
    (SettingsSection::Operation, "Tab groups"),
    (SettingsSection::Export, "Gain adjustment"),
    (SettingsSection::Export, "Prefix filename"),
    (SettingsSection::Export, "Suffix filename"),
    (SettingsSection::Export, "Replace spaces with underscore"),
    (SettingsSection::Export, "Force UCS naming on export"),
    (SettingsSection::Ucs, "Force UCS naming structure on export"),
];

/// Lower is better. Substring hits rank by position; in-order subsequence
/// hits rank after every substring hit.
fn fuzzy_score(query: &str, text: &str) -> Option<usize> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    let text = text.to_ascii_lowercase();
    if let Some(pos) = text.find(&q) {
        return Some(pos);
    }
    let mut chars = text.chars();
    let mut span = 0;
    for qc in q.chars().filter(|c| !c.is_whitespace()) {
        span += chars.position(|c| c == qc)? + 1;
    }
    Some(1000 + span)
}

/// Best matching rows for the Find dropdown, best first.
fn setting_suggestions(query: &str, limit: usize) -> Vec<(SettingsSection, &'static str)> {
    let mut hits: Vec<_> = SETTING_ROWS
        .iter()
        .filter_map(|&(sec, label)| fuzzy_score(query, label).map(|s| (s, sec, label)))
        .collect();
    hits.sort_by_key(|&(s, _, label)| (s, label.len()));
    hits.into_iter()
        .take(limit)
        .map(|(_, sec, label)| (sec, label))
        .collect()
}

/// Rows hide when Find matches other rows in their section; a section shown
/// only through its keywords keeps all of its rows.
fn row_visible(label: &str, filter: &str) -> bool {
    if filter.trim().is_empty() {
        return true;
    }
    let Some(&(sec, _)) = SETTING_ROWS.iter().find(|&&(_, l)| l == label) else {
        return true;
    };
    fuzzy_score(filter, label).is_some()
        || !SETTING_ROWS
            .iter()
            .any(|&(s, l)| s == sec && fuzzy_score(filter, l).is_some())
}

/// Keyboard focus ring for custom-painted widgets, whose egui default never draws.
fn paint_focus_ring(ui: &Ui, rect: Rect, rounding: f32, t: &UiTokens) {
    ui.painter().rect_stroke(
        rect,
        CornerRadius::from(rounding),
        Stroke::new(2.0_f32, t.focus_ring),
        egui::StrokeKind::Middle,
    );
}

const SETTINGS_FIND_ID: &str = "settings_find_query";
const SETTINGS_FOCUS_ID: &str = "settings_focus_row";
const SETTINGS_FOCUS_SECS: f64 = 1.5;

fn setting_row(ui: &mut Ui, label: &str, t: &UiTokens, control: impl FnOnce(&mut Ui)) {
    let query = ui
        .ctx()
        .data(|d| d.get_temp::<String>(Id::new(SETTINGS_FIND_ID)))
        .unwrap_or_default();
    if !row_visible(label, &query) {
        return;
    }
    let row = ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(260.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(260.0);
                ui.set_max_width(260.0);
                ui.label(RichText::new(label).size(FONT_H2).color(t.text_secondary));
            },
        );
        control(ui);
    });
    // Picked from the Find dropdown: scroll to this row once, then pulse an outline.
    let focus_id = Id::new(SETTINGS_FOCUS_ID);
    if let Some((target, start, scrolled)) = ui
        .ctx()
        .data(|d| d.get_temp::<(String, f64, bool)>(focus_id))
    {
        if target == label {
            let age = ui.input(|i| i.time) - start;
            if age > SETTINGS_FOCUS_SECS {
                ui.ctx()
                    .data_mut(|d| d.remove::<(String, f64, bool)>(focus_id));
            } else {
                if !scrolled {
                    ui.scroll_to_rect(row.response.rect, Some(Align::Center));
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(focus_id, (target, start, true)));
                }
                let fade = (1.0 - age / SETTINGS_FOCUS_SECS) as f32;
                ui.painter().rect_stroke(
                    row.response.rect.expand(2.0),
                    CornerRadius::from(RADIUS),
                    Stroke::new(1.0_f32, t.accent.gamma_multiply(fade)),
                    egui::StrokeKind::Middle,
                );
                ui.ctx().request_repaint();
            }
        }
    }
    ui.add_space(4.0);
}

fn pill_toggle(ui: &mut Ui, on: &mut bool, t: &UiTokens) -> bool {
    let desired = Vec2::new(34.0, 18.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    if resp.has_focus() {
        paint_focus_ring(ui, rect.expand(1.0), RADIUS_PILL, t);
    }
    let p = ui.painter();
    let bg = if *on { t.accent } else { t.toggle_off_bg };
    p.rect_filled(rect, CornerRadius::from(RADIUS_PILL), bg);
    if !*on {
        if let Some(border) = t.toggle_border {
            p.rect_stroke(
                rect,
                CornerRadius::from(RADIUS_PILL),
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Middle,
            );
        }
    }
    let knob_x = if *on {
        rect.right() - 9.0
    } else {
        rect.left() + 9.0
    };
    let knob_col = if *on {
        t.toggle_on_knob
    } else {
        t.toggle_off_knob
    };
    p.circle_filled(Pos2::new(knob_x, rect.center().y), 6.5, knob_col);
    resp.clicked()
}

fn col_toggle(ui: &mut Ui, label: &str, val: &mut bool, t: &UiTokens) {
    ui.horizontal(|ui| {
        pill_toggle(ui, val, t);
        ui.label(RichText::new(label).size(FONT_H2).color(t.text_primary));
    });
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn clicking_a_suggestion_fills_search_after_pointer_release() {
        let mut app = SFXCraftApp::new(None, Some("home".into()));
        app.search_history = vec!["rain".into()];
        let ctx = egui::Context::default();
        let frame = |app: &mut SFXCraftApp, events| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 820.0))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.ui_frame(ctx));
        };
        frame(&mut app, vec![]);
        ctx.memory_mut(|m| m.request_focus(Id::new("search_edit")));
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let popup = ctx.memory(|m| m.area_rect(Id::new("search_autocomplete_area")).unwrap());
        let pos = popup.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut app, vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![button(false)]);
        frame(&mut app, vec![]);
        assert_eq!(app.current_tab().search_query, "rain");
        assert!(matches!(app.current_tab().view, ViewKind::AllLocal));
        assert!(!custom_popup_open(&ctx, Id::new("search_autocomplete")));
    }
}

/// Format seconds as an m:ss.cc clock.
fn format_clock(secs: f32) -> String {
    let secs = secs.max(0.0);
    let m = (secs / 60.0).floor() as u32;
    format!("{}:{:05.2}", m, secs - m as f32 * 60.0)
}

#[derive(Clone, Copy, PartialEq)]
enum PlayIcon {
    Play,
    Pause,
    Rewind,
    Options,
    FindSimilar,
}

#[derive(Clone, Copy, PartialEq)]
enum ButtonStyle {
    /// Icon only, no background fill.
    Bare,
    /// Circular button, radius 18.
    Round,
    /// Feature not built yet: dimmed, no click.
    Disabled,
}

fn icon_button(
    ui: &mut Ui,
    size: Vec2,
    icon: PlayIcon,
    style: ButtonStyle,
    tip: &str,
    t: &UiTokens,
) -> egui::Response {
    let sense = if style == ButtonStyle::Disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = resp.hovered() && style != ButtonStyle::Disabled;
    let p = ui.painter();
    match style {
        ButtonStyle::Round => {
            let fill = if hovered { t.bg_hover } else { t.bg_raised };
            p.circle_filled(rect.center(), size.x / 2.0, fill);
        }
        ButtonStyle::Disabled => {
            let fill = if hovered { t.bg_hover } else { t.bg_raised };
            p.rect_filled(rect, CornerRadius::from(RADIUS), fill);
        }
        ButtonStyle::Bare => {}
    }
    let col = match style {
        ButtonStyle::Disabled => t.text_muted,
        _ if hovered || style == ButtonStyle::Round => t.text_bright,
        _ => t.text_primary,
    };
    paint_play_icon(p, rect.center(), icon, col);
    resp.on_hover_text(tip)
}

fn paint_play_icon(p: &egui::Painter, c: Pos2, icon: PlayIcon, col: Color32) {
    let st = Stroke::new(1.5_f32, col);
    let tri = |p: &egui::Painter, cx: f32, half: f32, right: bool| {
        let d = if right { 1.0 } else { -1.0 };
        p.add(Shape::convex_polygon(
            vec![
                Pos2::new(cx + d * half, c.y),
                Pos2::new(cx - d * half, c.y - half * 1.2),
                Pos2::new(cx - d * half, c.y + half * 1.2),
            ],
            col,
            Stroke::NONE,
        ));
    };
    match icon {
        PlayIcon::Play => tri(p, c.x + 1.0, 6.0, true),
        PlayIcon::Pause => {
            for dx in [-3.5_f32, 3.5] {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x + dx, c.y), Vec2::new(3.0, 11.0)),
                    0.0,
                    col,
                );
            }
        }
        PlayIcon::Rewind => {
            p.line_segment(
                [
                    Pos2::new(c.x - 5.0, c.y - 5.0),
                    Pos2::new(c.x - 5.0, c.y + 5.0),
                ],
                st,
            );
            tri(p, c.x + 1.0, 4.5, false);
        }
        PlayIcon::Options => {
            for dx in [-5.0_f32, 0.0, 5.0] {
                p.circle_filled(Pos2::new(c.x + dx, c.y), 1.4, col);
            }
        }
        PlayIcon::FindSimilar => {
            p.circle_stroke(Pos2::new(c.x - 3.0, c.y), 4.5, st);
            p.circle_stroke(Pos2::new(c.x + 3.0, c.y), 4.5, st);
        }
    }
}

/// 8x8 loop badge pinned to the play button's bottom-right.
fn paint_loop_badge(p: &egui::Painter, r: Rect, t: &UiTokens) {
    p.rect_filled(r, CornerRadius::from(RADIUS_XS), t.accent);
    p.circle_stroke(r.center(), 2.0, Stroke::new(1.0_f32, t.on_accent));
}

#[derive(Clone, Copy)]
enum StripIcon {
    Spectrogram,
    Waveform,
    Compact,
}

/// 16x16 toggle in the info strip; returns true when clicked.
fn strip_toggle(ui: &mut Ui, icon: StripIcon, on: &mut bool, tip: &str, t: &UiTokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
    if resp.has_focus() {
        paint_focus_ring(ui, rect.expand(1.0), RADIUS, t);
    }
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::from(RADIUS), t.overlay_hover);
    }
    let col = if *on { t.accent } else { t.text_secondary };
    let st = Stroke::new(1.2_f32, col);
    let c = rect.center();
    match icon {
        StripIcon::Spectrogram => {
            for (i, h) in [3.0_f32, 6.0, 4.0].iter().enumerate() {
                let x = c.x - 3.0 + i as f32 * 3.0;
                p.line_segment([Pos2::new(x, c.y + 4.0), Pos2::new(x, c.y + 4.0 - h)], st);
            }
        }
        StripIcon::Waveform => {
            for (i, h) in [2.0_f32, 5.0, 3.0, 6.0].iter().enumerate() {
                let x = c.x - 4.5 + i as f32 * 3.0;
                p.line_segment([Pos2::new(x, c.y - h), Pos2::new(x, c.y + h)], st);
            }
        }
        StripIcon::Compact => {
            let (a, b) = if *on { (-3.0, 3.0) } else { (3.0, -3.0) };
            p.line_segment([Pos2::new(c.x - 4.0, c.y + a), Pos2::new(c.x, c.y + b)], st);
            p.line_segment([Pos2::new(c.x, c.y + b), Pos2::new(c.x + 4.0, c.y + a)], st);
        }
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    if clicked {
        *on = !*on;
    }
    clicked
}

/// Submenu entry with a painted chevron. egui's built-in arrow is the font glyph "⏵", which
/// falls back to another font and sits above the text's vertical center.
pub(crate) fn menu_submenu<R>(
    ui: &mut Ui,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::Response {
    let btn = egui::Button::new(label)
        .right_text("    ")
        .min_size(Vec2::new(ui.available_width(), 22.0));
    let (resp, _) = egui::containers::menu::SubMenuButton::from_button(btn).ui(ui, add_contents);
    let visuals = if ui.is_enabled() {
        ui.style().interact(&resp)
    } else {
        &ui.visuals().widgets.noninteractive
    };
    let c = Pos2::new(
        resp.rect.right() - ui.spacing().button_padding.x - 3.0,
        resp.rect.center().y,
    );
    ui.painter().add(Shape::line(
        vec![
            c + Vec2::new(-1.5, -3.5),
            c + Vec2::new(1.5, 0.0),
            c + Vec2::new(-1.5, 3.5),
        ],
        Stroke::new(1.3_f32, visuals.fg_stroke.color),
    ));
    resp
}

/// Open state for popups drawn with a custom `Area`. egui's own popup state closes any popup
/// that is not rendered through `egui::Popup` every frame, which would drop these on the
/// frame a press moves focus away from the anchor.
fn custom_popup_open(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("custom_popup_open")))
        .unwrap_or(false)
}

fn set_custom_popup(ctx: &egui::Context, id: Id, open: bool) {
    ctx.data_mut(|d| d.insert_temp(id.with("custom_popup_open"), open));
}

/// Combo box for one channel-routing target; true when the value changed.
fn route_combo(ui: &mut egui::Ui, id: &str, slot: &mut RouteTarget) -> bool {
    let mut next = *slot;
    egui::ComboBox::from_id_salt(id)
        .selected_text(next.label())
        .width(280.0)
        .show_ui(ui, |ui| {
            for target in RouteTarget::ALL {
                ui.selectable_value(&mut next, target, target.label());
            }
        });
    let changed = next != *slot;
    *slot = next;
    changed
}

#[cfg(test)]
mod tests {
    #[test]
    fn metadata_groups_skip_empty_groups_and_rows() {
        assert!(metadata_groups(&SoundMetadata::default()).is_empty());
        let m = SoundMetadata {
            category: "DOORS".into(),
            artist: "Jo".into(),
            originator_date: "2026-12-13".into(),
            ..Default::default()
        };
        let g = metadata_groups(&m);
        let titles: Vec<_> = g.iter().map(|(t, _)| *t).collect();
        assert_eq!(titles, ["Library", "Recording", "Tags"]);
        assert_eq!(g[0].1, [("Category", "DOORS".to_string())]);
        assert_eq!(g[1].1, [("Origination", "2026-12-13".to_string())]);
        assert_eq!(g[2].1, [("Artist", "Jo".to_string())]);
    }

    use super::*;

    #[test]
    fn settings_filter_empty_shows_only_current() {
        for &cur in &ALL_SETTINGS_SECTIONS {
            for &sec in &ALL_SETTINGS_SECTIONS {
                assert_eq!(section_shown(sec, cur, ""), sec == cur);
            }
        }
    }

    #[test]
    fn settings_filter_matches_expected_sections() {
        let matched: Vec<_> = ALL_SETTINGS_SECTIONS
            .into_iter()
            .filter(|&s| section_shown(s, SettingsSection::Appearance, "ucs"))
            .collect();
        assert_eq!(matched, vec![SettingsSection::Export, SettingsSection::Ucs]);

        let none: Vec<_> = ALL_SETTINGS_SECTIONS
            .into_iter()
            .filter(|&s| section_shown(s, SettingsSection::Appearance, "nonexistent_xyz"))
            .collect();
        assert!(none.is_empty());
    }

    #[test]
    fn settings_row_table_covers_all_setting_rows() {
        let src = include_str!("ui.rs");
        let needle = "setting_row(ui, \"";
        let body = src.rsplit_once("#[cfg(test)]").unwrap().0;
        let mut found = 0;
        for chunk in body.split(needle).skip(1) {
            let label = chunk.split('"').next().unwrap();
            if label.is_empty() || label.contains('{') {
                continue;
            }
            found += 1;
            assert!(
                SETTING_ROWS.iter().any(|&(_, l)| l == label),
                "SETTING_ROWS missing {label:?}"
            );
        }
        assert!(found >= SETTING_ROWS.len());
    }

    #[test]
    fn settings_suggestions_rank_and_filter_rows() {
        let top = setting_suggestions("autoplay", 6);
        assert_eq!(top[0], (SettingsSection::Playback, "Autoplay"));
        assert!(top.iter().all(|&(s, _)| s == SettingsSection::Playback));
        assert_eq!(
            setting_suggestions("thsrs", 3)[0].1,
            "Thesaurus",
            "subsequence match"
        );
        assert!(setting_suggestions("zzzz", 3).is_empty());
        assert!(row_visible("Loop", ""));
        assert!(!row_visible("Loop", "autoplay"));
        assert!(row_visible("Autoplay", "autoplay"));
        // Section reached only by keyword (no row match) keeps all its rows.
        assert!(row_visible("Prefix filename", "defaults"));
    }

    #[test]
    fn settings_keywords_are_non_empty_lowercase() {
        for &sec in &ALL_SETTINGS_SECTIONS {
            let kws = section_keywords(sec);
            assert!(!kws.is_empty(), "empty keywords for {sec:?}");
            for kw in kws {
                assert_eq!(*kw, kw.to_ascii_lowercase(), "non-lowercase keyword: {kw}");
            }
        }
    }
}

/// Accent line that fades in over a splitter's grip while it is hovered or dragged.
/// `vertical` is a line running top to bottom (a sidebar edge).
fn paint_splitter_handle(ui: &Ui, t: &UiTokens, resp: &egui::Response, vertical: bool) {
    let on = resp.hovered() || resp.dragged();
    let k = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("fade"), on, SPLITTER_FADE_SECS);
    if k <= 0.0 {
        return;
    }
    let r = resp.rect;
    let line = if vertical {
        Rect::from_center_size(
            r.right_center() - Vec2::new(SPLITTER_LINE * 0.5, 0.0),
            Vec2::new(SPLITTER_LINE, r.height()),
        )
    } else {
        Rect::from_center_size(
            r.center_top() + Vec2::new(0.0, SPLITTER_LINE * 0.5),
            Vec2::new(r.width(), SPLITTER_LINE),
        )
    };
    ui.painter()
        .rect_filled(line, 0.0, t.accent.gamma_multiply(k));
}

/// A centred-dialog window that sits above the modal dim scrim.
pub(crate) fn modal_window(title: impl Into<egui::WidgetText>) -> egui::Window<'static> {
    egui::Window::new(title).order(egui::Order::Foreground)
}

/// Fades a scrim over the whole app behind open modals and swallows clicks on it.
/// Windows made with `modal_window` draw above it.
fn paint_modal_dim(ctx: &egui::Context, t: &UiTokens, open: bool) {
    let k = ctx.animate_bool_with_time(Id::new("modal_dim_k"), open, MODAL_DIM_FADE_SECS);
    if k <= 0.0 {
        return;
    }
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("modal_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(open)
        .show(ctx, |ui| {
            ui.allocate_rect(screen, Sense::click_and_drag());
            ui.painter()
                .rect_filled(screen, 0.0, t.scrim.gamma_multiply(MODAL_DIM_ALPHA * k));
        });
}

/// One titled block of (label, value) rows in the metadata hover card.
type MetaGroup = (&'static str, Vec<(&'static str, String)>);

/// Non-empty embedded metadata, grouped for the hover card. Empty groups are dropped.
fn metadata_groups(m: &SoundMetadata) -> Vec<MetaGroup> {
    let origination = format!("{} {}", m.originator_date, m.originator_time);
    let spec: [(&'static str, Vec<(&'static str, &str)>); 3] = [
        (
            "Library",
            vec![
                ("Description", &m.bext_description),
                ("Category", &m.category),
                ("Subcategory", &m.subcategory),
                ("User category", &m.user_category),
                ("CatID", &m.cat_id),
            ],
        ),
        (
            "Recording",
            vec![
                ("Scene", &m.scene),
                ("Take", &m.take),
                ("Tape", &m.tape),
                ("Comment", &m.user_comment),
                ("Originator", &m.originator),
                ("Origination", origination.trim()),
            ],
        ),
        (
            "Tags",
            vec![
                ("Title", &m.title),
                ("Artist", &m.artist),
                ("Album", &m.album),
                ("Year", &m.year),
                ("Genre", &m.genre),
                ("Comment", &m.comment),
            ],
        ),
    ];
    spec.into_iter()
        .map(|(title, rows)| {
            let rows: Vec<_> = rows
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(l, v)| (l, v.to_string()))
                .collect();
            (title, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}

/// Hover card body: a section header per group, divided by a border line, with a
/// label/value grid under each. Frame comes from the themed tooltip style.
fn render_metadata_card(ui: &mut Ui, groups: &[MetaGroup], t: &UiTokens) {
    ui.set_max_width(TOOLTIP_MAX_W);
    for (i, (title, rows)) in groups.iter().enumerate() {
        if i > 0 {
            ui.add_space(GAP_SECTION);
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, t.border);
            ui.add_space(GAP_SECTION);
        }
        ui.label(
            RichText::new(*title)
                .size(FONT_BODY)
                .color(t.text_secondary)
                .strong(),
        );
        ui.add_space(GAP_KV_GRID.y);
        egui::Grid::new(ui.id().with(("meta_card", *title)))
            .num_columns(2)
            .min_col_width(TOOLTIP_LABEL_W)
            .spacing(GAP_KV_GRID)
            .show(ui, |ui| {
                for (label, value) in rows {
                    ui.label(RichText::new(*label).size(FONT_BODY).color(t.text_muted));
                    ui.label(RichText::new(value).size(FONT_BODY).color(t.text_primary));
                    ui.end_row();
                }
            });
    }
}
