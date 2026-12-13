use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SynthKind {
    UiButton(u8),
    UiCancel(u8),
    UiClick(u8),
    UiToggle(u8),
    CoinPickup(u8),
    PurchaseChime(u8),
    AlertPing(u8),
    LevelUp(u8),
    DaggerSwing(u8),
    SwordUnsheathe(u8),
    HeavyPunch(u8),
    ShieldBlock(u8),
    RainLoop,
    WindGust,
    ForestBirds,
    OceanWaves,
    CityHum,
    SubwayRumble,
    PlasmaPulse(u8),
    HoloOpen(u8),
    WarpCharge(u8),
    HealShimmer(u8),
    FireballCast(u8),
    PotionDrink(u8),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SoundItem {
    pub id: String,
    pub name: String,
    pub file_path: Option<PathBuf>,
    pub synth_kind: Option<SynthKind>,
    pub duration_secs: f32,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub pack_name: String,
    pub subfolder: String,
    pub library_path: String,
    pub description: String,
    pub category: String,
    pub ucs_code: String,
    pub file_format: String,
    pub is_local_disk: bool,
    /// Embedded file metadata (BWF/iXML/INFO/ID3/Vorbis). Empty for synth and demo items.
    #[serde(default)]
    pub metadata: SoundMetadata,
}

/// Metadata read from inside an audio file. Read-only; source files are never modified.
/// Every field is empty when the file does not carry it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundMetadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub genre: String,
    pub comment: String,
    /// BWF `bext` description.
    pub bext_description: String,
    pub originator: String,
    pub originator_date: String,
    pub originator_time: String,
    /// BWF time reference (sample count since midnight).
    pub time_reference: Option<u64>,
    /// iXML CATEGORY / SUBCATEGORY / USER_CATEGORY / CATID.
    pub category: String,
    pub subcategory: String,
    pub user_category: String,
    pub cat_id: String,
    pub scene: String,
    pub take: String,
    pub tape: String,
    pub user_comment: String,
}

impl SoundMetadata {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl SoundItem {
    pub fn format_label(&self) -> String {
        if self.file_format.eq_ignore_ascii_case("ogg") {
            "ogg".to_string()
        } else if self.file_format.eq_ignore_ascii_case("mp3") {
            "mp3".to_string()
        } else {
            let sr_khz = self.sample_rate / 1000;
            format!("{} {}", sr_khz, self.bit_depth)
        }
    }

    pub fn duration_label(&self) -> String {
        let total = self.duration_secs.round().max(1.0) as u32;
        let mins = total / 60;
        let secs = total % 60;
        format!("{}:{:02}", mins, secs)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserCollection {
    pub id: String,
    pub name: String,
    pub color: [u8; 3],
    pub sound_ids: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CuratedCollection {
    pub id: &'static str,
    pub name: &'static str,
    pub keywords: &'static [&'static str],
    pub color_a: [u8; 3],
    pub color_b: [u8; 3],
    pub motif: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    #[default]
    Orange,
    ModernBlue,
}

impl AppTheme {
    pub const ALL: [AppTheme; 2] = [AppTheme::Orange, AppTheme::ModernBlue];

    pub fn label(self) -> &'static str {
        match self {
            AppTheme::Orange => "SFXCraft Orange",
            AppTheme::ModernBlue => "Modern Blue",
        }
    }
}

/// DiceBear CC0 1.0 avatar style used for collection cards (generated natively offline).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CollectionArtStyle {
    #[default]
    ShapeGrid,
    Shapes,
    Rings,
    Glass,
    Waves,
    Triangles,
    Blobs,
    Constellation,
    Planets,
    Identicon,
    Marbles,
    Weave,
}

impl CollectionArtStyle {
    pub const ALL: [CollectionArtStyle; 12] = [
        CollectionArtStyle::ShapeGrid,
        CollectionArtStyle::Shapes,
        CollectionArtStyle::Rings,
        CollectionArtStyle::Glass,
        CollectionArtStyle::Waves,
        CollectionArtStyle::Triangles,
        CollectionArtStyle::Blobs,
        CollectionArtStyle::Constellation,
        CollectionArtStyle::Planets,
        CollectionArtStyle::Identicon,
        CollectionArtStyle::Marbles,
        CollectionArtStyle::Weave,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CollectionArtStyle::ShapeGrid => "Shape Grid",
            CollectionArtStyle::Shapes => "Shapes",
            CollectionArtStyle::Rings => "Rings",
            CollectionArtStyle::Glass => "Glass",
            CollectionArtStyle::Waves => "Waves",
            CollectionArtStyle::Triangles => "Triangles",
            CollectionArtStyle::Blobs => "Blobs",
            CollectionArtStyle::Constellation => "Constellation",
            CollectionArtStyle::Planets => "Planets",
            CollectionArtStyle::Identicon => "Identicon",
            CollectionArtStyle::Marbles => "Marbles",
            CollectionArtStyle::Weave => "Weave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PitchSliderMode {
    Semitones,
    Percent,
}

/// Search modes of the advanced search popup; drives the bar placeholder.
/// Locally all available modes run the same keyword match until the local model milestone lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchMode {
    NaturalLanguage,
    Balanced,
    Keywords,
}

/// How the left sidebar is displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarMode {
    /// Full sidebar: libraries, collections, history.
    Main,
    /// Top-level navigation rows only (no expandable trees).
    NavOnly,
    /// Narrow strip with compact icons.
    Minimized,
}

impl SidebarMode {
    pub const ALL: [SidebarMode; 3] = [
        SidebarMode::Main,
        SidebarMode::NavOnly,
        SidebarMode::Minimized,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SidebarMode::Main => "Full",
            SidebarMode::NavOnly => "Navigation only",
            SidebarMode::Minimized => "Minimized",
        }
    }

    /// `NavOnly` is parked: it doesn't fit the app styling yet. The variant and its
    /// renderer stay so it can be re-enabled by flipping this to `true`.
    pub const NAV_ONLY_ENABLED: bool = false;

    /// Next mode in the cycle (wraps), skipping disabled modes.
    pub fn next(self) -> SidebarMode {
        match self {
            SidebarMode::Main if Self::NAV_ONLY_ENABLED => SidebarMode::NavOnly,
            SidebarMode::Main => SidebarMode::Minimized,
            SidebarMode::NavOnly => SidebarMode::Minimized,
            SidebarMode::Minimized => SidebarMode::Main,
        }
    }
}

/// Search-in scope from the advanced search popup, over the fields we actually hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchIn {
    AllColumns,
    NameAndDescription,
    Name,
    Description,
    Category,
    UcsCode,
}

impl SearchIn {
    pub fn label(self) -> &'static str {
        match self {
            SearchIn::AllColumns => "All columns",
            SearchIn::NameAndDescription => "Name and description",
            SearchIn::Name => "Name",
            SearchIn::Description => "Description",
            SearchIn::Category => "Category",
            SearchIn::UcsCode => "UCS code",
        }
    }

    pub const ALL: [SearchIn; 6] = [
        SearchIn::AllColumns,
        SearchIn::NameAndDescription,
        SearchIn::Name,
        SearchIn::Description,
        SearchIn::Category,
        SearchIn::UcsCode,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelMode {
    Stereo,
    LeftOnly,
    RightOnly,
    MonoSum,
    SwapStereo,
}

impl ChannelMode {
    pub fn label(&self) -> &'static str {
        match self {
            ChannelMode::Stereo => "L+R",
            ChannelMode::LeftOnly => "L",
            ChannelMode::RightOnly => "R",
            ChannelMode::MonoSum => "Mono",
            ChannelMode::SwapStereo => "Swap",
        }
    }
}

/// Which output channel(s) a source channel is sent to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteTarget {
    Left,
    Right,
    Both,
    Off,
}

impl RouteTarget {
    pub const ALL: [RouteTarget; 4] = [
        RouteTarget::Left,
        RouteTarget::Right,
        RouteTarget::Both,
        RouteTarget::Off,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            RouteTarget::Left => "Left output",
            RouteTarget::Right => "Right output",
            RouteTarget::Both => "Both outputs",
            RouteTarget::Off => "Muted",
        }
    }
}

/// Persisted playback routing: where each (post channel-mode) source channel goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelRouting {
    pub left: RouteTarget,
    pub right: RouteTarget,
}

impl Default for ChannelRouting {
    fn default() -> Self {
        Self {
            left: RouteTarget::Left,
            right: RouteTarget::Right,
        }
    }
}

impl ChannelRouting {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    pub fn apply(&self, [l, r]: [f32; 2]) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for (src, target) in [(l, self.left), (r, self.right)] {
            match target {
                RouteTarget::Left => out[0] += src,
                RouteTarget::Right => out[1] += src,
                RouteTarget::Both => {
                    out[0] += src;
                    out[1] += src;
                }
                RouteTarget::Off => {}
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportGainMode {
    Off,
    NormalizeMinus1dB,
    Normalize0dB,
    ApplyPlayerGain,
}

impl ExportGainMode {
    pub fn label(&self) -> &'static str {
        match self {
            ExportGainMode::Off => "Off",
            ExportGainMode::NormalizeMinus1dB => "Normalize (-1 dB)",
            ExportGainMode::Normalize0dB => "Normalize (0 dB)",
            ExportGainMode::ApplyPlayerGain => "Apply player gain",
        }
    }
}

/// File list columns in model order. The hidden icon column 0 is not listed; the star/menu
/// zone is always drawn by the list itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileColumn {
    Name,
    Duration,
    Format,
    Channels,
    Library,
    Description,
    Originator,
    Tape,
    Scene,
    Take,
    Note,
    Project,
    Category,
    Reference,
    OriginationDate,
    DateAdded,
    FileFormat,
    FilePath,
    SmartDescription,
    UcsCategory,
    UcsSubCategory,
    UcsFxName,
    UcsCreatorId,
    UcsSourceId,
    UcsUserCategory,
    UcsVendorCategory,
    UcsUserData,
}

impl FileColumn {
    pub const ALL: [FileColumn; 27] = [
        FileColumn::Name,
        FileColumn::Duration,
        FileColumn::Format,
        FileColumn::Channels,
        FileColumn::Library,
        FileColumn::Description,
        FileColumn::Originator,
        FileColumn::Tape,
        FileColumn::Scene,
        FileColumn::Take,
        FileColumn::Note,
        FileColumn::Project,
        FileColumn::Category,
        FileColumn::Reference,
        FileColumn::OriginationDate,
        FileColumn::DateAdded,
        FileColumn::FileFormat,
        FileColumn::FilePath,
        FileColumn::SmartDescription,
        FileColumn::UcsCategory,
        FileColumn::UcsSubCategory,
        FileColumn::UcsFxName,
        FileColumn::UcsCreatorId,
        FileColumn::UcsSourceId,
        FileColumn::UcsUserCategory,
        FileColumn::UcsVendorCategory,
        FileColumn::UcsUserData,
    ];

    /// Header text (the file list upper-cases it for display).
    pub fn label(self) -> &'static str {
        match self {
            FileColumn::Name => "Name",
            FileColumn::Duration => "Duration",
            FileColumn::Format => "Format",
            FileColumn::Channels => "Channels",
            FileColumn::Library => "Library",
            FileColumn::Description => "Description",
            FileColumn::Originator => "Originator",
            FileColumn::Tape => "Tape",
            FileColumn::Scene => "Scene",
            FileColumn::Take => "Take",
            FileColumn::Note => "Note",
            FileColumn::Project => "Project",
            FileColumn::Category => "Category",
            FileColumn::Reference => "Reference",
            FileColumn::OriginationDate => "Origination Date",
            FileColumn::DateAdded => "Date Added",
            FileColumn::FileFormat => "File Format",
            FileColumn::FilePath => "File Path",
            FileColumn::SmartDescription => "Smart Description",
            FileColumn::UcsCategory => "UCS Category",
            FileColumn::UcsSubCategory => "UCS SubCategory",
            FileColumn::UcsFxName => "UCS FXName",
            FileColumn::UcsCreatorId => "UCS CreatorID",
            FileColumn::UcsSourceId => "UCS SourceID",
            FileColumn::UcsUserCategory => "UCS UserCategory",
            FileColumn::UcsVendorCategory => "UCS VendorCategory",
            FileColumn::UcsUserData => "UCS UserData",
        }
    }

    pub fn default_width(self) -> f32 {
        match self {
            FileColumn::Name => 240.0,
            FileColumn::Duration => 72.0,
            FileColumn::Format => 80.0,
            FileColumn::Channels => 80.0,
            FileColumn::Library => 200.0,
            FileColumn::Description => 260.0,
            FileColumn::FilePath | FileColumn::SmartDescription => 260.0,
            FileColumn::OriginationDate | FileColumn::DateAdded => 130.0,
            FileColumn::Tape | FileColumn::Scene | FileColumn::Take => 80.0,
            _ => 120.0,
        }
    }

    /// Value shown in this column. Columns SFXCraft has no data for read as empty.
    pub fn cell_text(self, s: &SoundItem) -> String {
        match self {
            FileColumn::Name => s.name.clone(),
            FileColumn::Duration => s.duration_label(),
            FileColumn::Format => s.format_label(),
            FileColumn::Channels => s.channels.to_string(),
            FileColumn::Library => s.library_path.clone(),
            FileColumn::Description | FileColumn::SmartDescription => s.description.clone(),
            FileColumn::Category => s.category.clone(),
            FileColumn::FileFormat => s.file_format.clone(),
            FileColumn::FilePath => s
                .file_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            FileColumn::UcsCategory => s.ucs_code.clone(),
            _ => String::new(),
        }
    }
}

/// Which file list columns are shown, in display order, plus any user-resized widths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnVisibility {
    pub shown: Vec<FileColumn>,
    /// User-resized widths; columns not listed use `FileColumn::default_width`.
    pub widths: Vec<(FileColumn, f32)>,
}

impl ColumnVisibility {
    pub const MIN_WIDTH: f32 = 40.0;
    pub const MAX_WIDTH: f32 = 800.0;

    pub fn has(&self, col: FileColumn) -> bool {
        self.shown.contains(&col)
    }

    /// Show or hide a column. No-op when the state already matches, so it is safe to call every
    /// frame. A newly shown column lands before the first shown column that follows it in model
    /// order (end of the list if none), which keeps a user-reordered list intact.
    pub fn set(&mut self, col: FileColumn, on: bool) {
        if self.has(col) == on {
            return;
        }
        if !on {
            self.shown.retain(|c| *c != col);
            return;
        }
        let pos = |c: &FileColumn| FileColumn::ALL.iter().position(|a| a == c);
        let mine = pos(&col);
        let at = self
            .shown
            .iter()
            .position(|c| pos(c) > mine)
            .unwrap_or(self.shown.len());
        self.shown.insert(at, col);
    }

    /// The user-resized width, if any.
    pub fn custom_width(&self, col: FileColumn) -> Option<f32> {
        self.widths.iter().find(|(c, _)| *c == col).map(|(_, w)| *w)
    }

    pub fn width(&self, col: FileColumn) -> f32 {
        self.custom_width(col)
            .unwrap_or_else(|| col.default_width())
    }

    pub fn set_width(&mut self, col: FileColumn, w: f32) {
        let w = w.clamp(Self::MIN_WIDTH, Self::MAX_WIDTH);
        match self.widths.iter_mut().find(|(c, _)| *c == col) {
            Some(entry) => entry.1 = w,
            None => self.widths.push((col, w)),
        }
    }

    /// Move `col` so it ends up at index `to` of the shown list (clamped).
    pub fn move_to(&mut self, col: FileColumn, to: usize) {
        let Some(from) = self.shown.iter().position(|c| *c == col) else {
            return;
        };
        let c = self.shown.remove(from);
        self.shown.insert(to.min(self.shown.len()), c);
    }

    pub fn reset_widths(&mut self) {
        self.widths.clear();
    }
}

impl Default for ColumnVisibility {
    fn default() -> Self {
        Self {
            shown: vec![
                FileColumn::Name,
                FileColumn::Duration,
                FileColumn::Format,
                FileColumn::Channels,
                FileColumn::Library,
                FileColumn::Description,
                FileColumn::Category,
            ],
            widths: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)] // settings gain fields over time; old saves load with defaults for new keys
pub struct AppSettings {
    pub theme: AppTheme,
    pub collection_art_style: CollectionArtStyle,
    pub selected_audio_device: Option<String>,
    pub autoplay: bool,
    pub start_from_first_transient: bool,
    pub pitch_slider_mode: PitchSliderMode,
    pub reset_pitch_on_new_file: bool,
    pub auto_expand_zero_crossing: bool,
    pub loop_playback: bool,
    pub start_playing_on_waveform_click: bool,
    pub play_from_last_playhead: bool,
    pub autoplay_next_file: bool,
    pub delay_autoplay_secs: f32,
    pub show_waveform: bool,
    pub show_spectrogram: bool,
    pub show_channel_selector: bool,
    pub reset_channel_on_new_file: bool,
    pub channel_routing: ChannelRouting,
    pub export_sample_rate: String,
    pub export_bit_depth: String,
    pub export_gain_mode: ExportGainMode,
    pub export_prefix_enabled: bool,
    pub export_prefix: String,
    pub export_suffix_enabled: bool,
    pub export_suffix: String,
    pub export_max_len: usize,
    pub export_replace_spaces: bool,
    pub force_ucs_naming: bool,
    pub columns: ColumnVisibility,
    /// File list font scale: 0 = 12px compact rows, 1 = 14px, 2 = 16px.
    pub file_list_font_size: u8,
    pub file_list_grid_lines: bool,
    pub search_mode: SearchMode,
    pub search_bar_size: f32,
    pub smart_sort: bool,
    pub thesaurus: bool,
    pub search_in: SearchIn,
    pub restore_tabs: RestoreTabsMode,
    pub sidebar_mode: SidebarMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: AppTheme::default(),
            collection_art_style: CollectionArtStyle::default(),
            selected_audio_device: None,
            autoplay: true,
            start_from_first_transient: true,
            pitch_slider_mode: PitchSliderMode::Semitones,
            reset_pitch_on_new_file: true,
            auto_expand_zero_crossing: false,
            loop_playback: false,
            start_playing_on_waveform_click: false,
            play_from_last_playhead: false,
            autoplay_next_file: false,
            delay_autoplay_secs: 0.0,
            show_waveform: true,
            show_spectrogram: true,
            show_channel_selector: true,
            reset_channel_on_new_file: true,
            channel_routing: ChannelRouting::default(),
            export_sample_rate: "Same as the source file".to_string(),
            export_bit_depth: "Same as the source file".to_string(),
            export_gain_mode: ExportGainMode::Off,
            export_prefix_enabled: false,
            export_prefix: "SFX_".to_string(),
            export_suffix_enabled: false,
            export_suffix: String::new(),
            export_max_len: 128,
            export_replace_spaces: false,
            force_ucs_naming: false,
            columns: ColumnVisibility::default(),
            file_list_font_size: 1,
            file_list_grid_lines: false,
            search_mode: SearchMode::Balanced,
            search_bar_size: 420.0, // Normal per the Search bar size menu
            smart_sort: false,
            thesaurus: true, // checked by default per the toggles row
            search_in: SearchIn::AllColumns,
            restore_tabs: RestoreTabsMode::Ask,
            sidebar_mode: SidebarMode::Main,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsSection {
    Appearance,
    Accessibility,
    AudioDevice,
    Playback,
    Waveform,
    ChannelSelector,
    Search,
    Operation,
    Export,
    Plugins,
    LocalDatabase,
    Columns,
    Ucs,
    Update,
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewKind {
    Home,
    AllLocal,
    Pack(String),
    Subfolder { pack: String, subfolder: String },
    Starred,
    MyCollectionsGrid,
    UserCollection(String),
    CuratedCollectionsGrid,
    CuratedCollection(String),
    Settings(SettingsSection),
}

#[derive(Clone, Debug)]
pub struct BrowserTab {
    pub id: usize,
    pub title: String,
    pub view: ViewKind,
    pub search_query: String,
}

/// A tab reduced to what survives a restart (the live `BrowserTab` also has a runtime id).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTab {
    pub title: String,
    pub view: ViewKind,
    pub search_query: String,
}

/// A named set of tabs the user saved to reopen later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabGroup {
    pub name: String,
    pub tabs: Vec<SavedTab>,
}

/// What to do with last session's tabs on launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RestoreTabsMode {
    #[default]
    Ask,
    Always,
    Never,
}

impl RestoreTabsMode {
    pub const ALL: [RestoreTabsMode; 3] = [
        RestoreTabsMode::Ask,
        RestoreTabsMode::Always,
        RestoreTabsMode::Never,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RestoreTabsMode::Ask => "Ask every time",
            RestoreTabsMode::Always => "Always restore",
            RestoreTabsMode::Never => "Never restore",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    BestMatch,
    Name,
    Duration,
    Format,
    Channels,
    Library,
    Category,
    SampleRate,
    BitRate,
}

impl SortColumn {
    pub fn label(self) -> &'static str {
        match self {
            SortColumn::BestMatch => "Best match",
            SortColumn::Name => "Name",
            SortColumn::Duration => "Duration",
            SortColumn::Format => "Format",
            SortColumn::Channels => "Channels",
            SortColumn::Library => "Library",
            SortColumn::Category => "Category",
            SortColumn::SampleRate => "Sample rate",
            SortColumn::BitRate => "Bit rate",
        }
    }

    pub const ALL: [SortColumn; 9] = [
        SortColumn::BestMatch,
        SortColumn::Name,
        SortColumn::Duration,
        SortColumn::Format,
        SortColumn::Channels,
        SortColumn::Library,
        SortColumn::Category,
        SortColumn::SampleRate,
        SortColumn::BitRate,
    ];
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct PersistedState {
    pub settings: AppSettings,
    pub starred_ids: HashSet<String>,
    pub collections: Vec<UserCollection>,
    pub local_folders: Vec<PathBuf>,
    pub search_history: Vec<String>,
    /// Sounds the user removed from the library view (files stay on disk).
    #[serde(default)]
    pub removed_ids: HashSet<String>,
    #[serde(default)]
    pub tab_groups: Vec<TabGroup>,
    /// Tabs open at last exit, for the restore-on-startup setting.
    #[serde(default)]
    pub last_tabs: Vec<SavedTab>,
    /// Main window position and size at last exit (logical points).
    #[serde(default)]
    pub window: Option<WindowGeometry>,
}

/// Persisted main-window placement. `pos` is the outer top-left, `size` the inner size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    #[serde(default)]
    pub maximized: bool,
}

/// Parallel keyword + exclusion (`-term`) search powered by Rayon.
pub fn search_sounds_parallel(sounds: &[SoundItem], query: &str) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return (0..sounds.len()).collect();
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    sounds
        .par_iter()
        .enumerate()
        .filter_map(|(idx, s)| {
            let hay = format!(
                "{} {} {} {} {} {}",
                s.name, s.description, s.category, s.library_path, s.ucs_code, s.file_format
            )
            .to_ascii_lowercase();
            let ok = terms.iter().all(|t| {
                if let Some(neg) = t.strip_prefix('-') {
                    !neg.is_empty() && !hay.contains(neg)
                } else {
                    hay.contains(t)
                }
            });
            ok.then_some(idx)
        })
        .collect()
}

/// Haystack for the search-in scope of the advanced search popup.
pub fn build_search_hay(s: &SoundItem, scope: SearchIn) -> String {
    match scope {
        SearchIn::AllColumns => format!(
            "{} {} {} {} {} {}",
            s.name, s.description, s.category, s.library_path, s.ucs_code, s.file_format
        )
        .to_ascii_lowercase(),
        SearchIn::NameAndDescription => {
            format!("{} {}", s.name, s.description).to_ascii_lowercase()
        }
        SearchIn::Name => s.name.to_ascii_lowercase(),
        SearchIn::Description => s.description.to_ascii_lowercase(),
        SearchIn::Category => s.category.to_ascii_lowercase(),
        SearchIn::UcsCode => s.ucs_code.to_ascii_lowercase(),
    }
}

/// Whole-word (and consecutive whole-phrase) containment, for the popup's
/// Match exactly list.
pub fn whole_word_contains(hay: &str, phrase: &str) -> bool {
    let words = |s: &str| -> Vec<String> {
        s.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let phrase_words = words(phrase.trim());
    if phrase_words.is_empty() {
        return true;
    }
    let hay_words = words(hay);
    hay_words
        .windows(phrase_words.len())
        .any(|w| w == phrase_words.as_slice())
}

/// Comma separated entries from the advanced search popup's line edits.
pub fn split_comma_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect()
}

pub fn curated_collections() -> Vec<CuratedCollection> {
    vec![
        CuratedCollection {
            id: "at_sea",
            name: "At Sea",
            keywords: &["ocean", "wave", "water", "sea", "rain"],
            color_a: [18, 92, 118],
            color_b: [8, 42, 66],
            motif: "waves",
        },
        CuratedCollection {
            id: "ui_menus",
            name: "UI & Menus",
            keywords: &["button", "click", "cancel", "toggle", "interface", "ui"],
            color_a: [52, 120, 214],
            color_b: [24, 52, 110],
            motif: "grid",
        },
        CuratedCollection {
            id: "fight",
            name: "Fight & Combat",
            keywords: &[
                "dagger", "sword", "punch", "shield", "impact", "weapon", "swing",
            ],
            color_a: [198, 72, 62],
            color_b: [86, 24, 28],
            motif: "slash",
        },
        CuratedCollection {
            id: "city_night",
            name: "City By Night",
            keywords: &["city", "subway", "urban", "hum", "rumble"],
            color_a: [44, 62, 108],
            color_b: [16, 20, 38],
            motif: "bars",
        },
        CuratedCollection {
            id: "forest",
            name: "In The Forest",
            keywords: &["forest", "bird", "wind", "nature", "rain"],
            color_a: [46, 128, 74],
            color_b: [18, 56, 34],
            motif: "trees",
        },
        CuratedCollection {
            id: "scifi",
            name: "Sci-Fi & Tech",
            keywords: &["plasma", "holo", "warp", "laser", "sci-fi", "tech"],
            color_a: [98, 66, 196],
            color_b: [28, 22, 74],
            motif: "rings",
        },
        CuratedCollection {
            id: "magic",
            name: "Magic & Fantasy",
            keywords: &["heal", "fireball", "potion", "magic", "shimmer", "fantasy"],
            color_a: [212, 134, 48],
            color_b: [94, 42, 18],
            motif: "spark",
        },
        CuratedCollection {
            id: "rewards",
            name: "Loot & Rewards",
            keywords: &["coin", "purchase", "level", "alert", "chime", "currency"],
            color_a: [214, 174, 42],
            color_b: [104, 72, 16],
            motif: "star",
        },
    ]
}

pub fn default_collections() -> Vec<UserCollection> {
    vec![
        UserCollection {
            id: "col_game_ui".to_string(),
            name: "Game UI Pack".to_string(),
            color: [242, 128, 92],
            sound_ids: vec![
                "demo:ui_btn_1".into(),
                "demo:ui_btn_2".into(),
                "demo:coin_1".into(),
                "demo:purchase_1".into(),
                "demo:alert_1".into(),
            ],
        },
        UserCollection {
            id: "col_combat".to_string(),
            name: "Combat Foley".to_string(),
            color: [78, 214, 102],
            sound_ids: vec![
                "demo:dagger_1".into(),
                "demo:dagger_2".into(),
                "demo:punch_1".into(),
                "demo:shield_1".into(),
            ],
        },
        UserCollection {
            id: "col_engine".to_string(),
            name: "Prototype Audio".to_string(),
            color: [86, 178, 246],
            sound_ids: vec![
                "demo:plasma_1".into(),
                "demo:holo_1".into(),
                "demo:heal_1".into(),
                "demo:rain_1".into(),
            ],
        },
    ]
}

pub fn default_starred_ids() -> HashSet<String> {
    [
        "demo:ui_btn_1",
        "demo:coin_1",
        "demo:level_1",
        "demo:dagger_1",
        "demo:punch_1",
        "demo:plasma_1",
        "demo:heal_1",
        "demo:ocean_1",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn build_demo_library() -> Vec<SoundItem> {
    let mut items = Vec::new();
    let mut add = |id: &str,
                   name: &str,
                   kind: SynthKind,
                   dur: f32,
                   sr: u32,
                   bd: u16,
                   ch: u16,
                   pack: &str,
                   sub: &str,
                   desc: &str,
                   cat: &str,
                   ucs: &str| {
        items.push(SoundItem {
            id: id.to_string(),
            name: name.to_string(),
            file_path: None,
            synth_kind: Some(kind),
            duration_secs: dur,
            sample_rate: sr,
            bit_depth: bd,
            channels: ch,
            pack_name: pack.to_string(),
            subfolder: sub.to_string(),
            library_path: format!("{}/{}", pack, sub),
            description: desc.to_string(),
            category: cat.to_string(),
            ucs_code: ucs.to_string(),
            file_format: "wav".to_string(),
            is_local_disk: false,
            metadata: SoundMetadata::default(),
        });
    };

    for i in 1..=6u8 {
        add(
            &format!("demo:ui_btn_{i}"),
            &format!("Button_Pressed_{i:02}"),
            SynthKind::UiButton(i),
            0.38,
            48000,
            24,
            1,
            "UI & Interface Essentials",
            "Actions",
            "Designed, UI, Interface, Click, Button, Menu",
            "Actions",
            "UIClk",
        );
    }
    for i in 1..=4u8 {
        add(
            &format!("demo:ui_cancel_{i}"),
            &format!("Cancel_{i:02}"),
            SynthKind::UiCancel(i),
            0.42,
            48000,
            24,
            1,
            "UI & Interface Essentials",
            "Actions",
            "Designed, UI, Back, Dismiss, Negative",
            "Actions",
            "UIBack",
        );
    }
    for i in 1..=4u8 {
        add(
            &format!("demo:ui_click_{i}"),
            &format!("Clicked_In_{i:02}"),
            SynthKind::UiClick(i),
            0.24,
            48000,
            24,
            1,
            "UI & Interface Essentials",
            "Actions",
            "Designed, UI, Tactile, Tick, Crisp",
            "Actions",
            "UIClk",
        );
    }
    for i in 1..=3u8 {
        add(
            &format!("demo:ui_toggle_{i}"),
            &format!("Switch_Toggle_{i:02}"),
            SynthKind::UiToggle(i),
            0.28,
            48000,
            24,
            1,
            "UI & Interface Essentials",
            "Menus",
            "Designed, UI, Switch, Toggle, State",
            "Menus",
            "UISwtch",
        );
    }
    for i in 1..=3u8 {
        add(
            &format!("demo:coin_{i}"),
            &format!("Coin_Collect_{i:02}"),
            SynthKind::CoinPickup(i),
            0.65,
            44100,
            16,
            2,
            "UI & Interface Essentials",
            "Currency",
            "Designed, Loot, Coin, Reward, Bright, Chime",
            "Currency",
            "UIRewd",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:purchase_{i}"),
            &format!("Item_Purchase_{i:02}"),
            SynthKind::PurchaseChime(i),
            0.95,
            44100,
            16,
            2,
            "UI & Interface Essentials",
            "Currency",
            "Designed, Shop, Purchase, Positive, Melodic",
            "Currency",
            "UIRewd",
        );
    }
    for i in 1..=3u8 {
        add(
            &format!("demo:alert_{i}"),
            &format!("Notification_Ping_{i:02}"),
            SynthKind::AlertPing(i),
            0.75,
            48000,
            24,
            2,
            "UI & Interface Essentials",
            "Notifications",
            "Designed, Alert, Notification, Bell, Clean",
            "Notifications",
            "UIAlrt",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:level_{i}"),
            &format!("Powerup_Upgrade_{i:02}"),
            SynthKind::LevelUp(i),
            1.45,
            48000,
            24,
            2,
            "UI & Interface Essentials",
            "Notifications",
            "Designed, Jingle, Level Up, Victory, Reward",
            "Notifications",
            "UIRewd",
        );
    }
    for i in 1..=4u8 {
        add(
            &format!("demo:dagger_{i}"),
            &format!("Dagger_Swing_{i:02}"),
            SynthKind::DaggerSwing(i),
            0.48,
            48000,
            24,
            2,
            "Combat & Weapon Foley",
            "Blades",
            "Weapon, Dagger, Whoosh, Swing, Fast, Combat",
            "Blades",
            "WEAPSwsh",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:sword_{i}"),
            &format!("Sword_Unsheathe_{i:02}"),
            SynthKind::SwordUnsheathe(i),
            0.92,
            48000,
            24,
            2,
            "Combat & Weapon Foley",
            "Blades",
            "Weapon, Metal, Blade, Draw, Ring, Fantasy",
            "Blades",
            "WEAPSwrd",
        );
    }
    for i in 1..=3u8 {
        add(
            &format!("demo:punch_{i}"),
            &format!("Heavy_Punch_{i:02}"),
            SynthKind::HeavyPunch(i),
            0.55,
            48000,
            24,
            2,
            "Combat & Weapon Foley",
            "Impacts",
            "Fight, Impact, Punch, Hit, Body, Thump",
            "Impacts",
            "FGHTImpt",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:shield_{i}"),
            &format!("Shield_Block_{i:02}"),
            SynthKind::ShieldBlock(i),
            0.72,
            48000,
            24,
            2,
            "Combat & Weapon Foley",
            "Impacts",
            "Fight, Armor, Metal, Clang, Parry, Defend",
            "Impacts",
            "METLImpt",
        );
    }
    add(
        "demo:rain_1",
        "Rain_Steady_Loop",
        SynthKind::RainLoop,
        2.4,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Nature",
        "Weather, Rain, Water, Ambience, Loop, Calm",
        "Nature",
        "RAINLght",
    );
    add(
        "demo:wind_1",
        "Mountain_Wind_Gust",
        SynthKind::WindGust,
        2.2,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Nature",
        "Weather, Wind, Gust, Air, Outdoor, Cold",
        "Nature",
        "WINDGust",
    );
    add(
        "demo:birds_1",
        "Forest_Morning_Birds",
        SynthKind::ForestBirds,
        2.1,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Nature",
        "Forest, Birds, Chirp, Woodland, Nature, Day",
        "Nature",
        "AMBForst",
    );
    add(
        "demo:ocean_1",
        "Ocean_Waves_Shore",
        SynthKind::OceanWaves,
        2.6,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Nature",
        "Sea, Ocean, Waves, Beach, Water, Surf",
        "Nature",
        "WATROcn",
    );
    add(
        "demo:city_1",
        "City_Night_Hum",
        SynthKind::CityHum,
        2.2,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Urban",
        "City, Night, Urban, Distant, Traffic, Drone",
        "Urban",
        "AMBCity",
    );
    add(
        "demo:subway_1",
        "Subway_Tunnel_Rumble",
        SynthKind::SubwayRumble,
        2.4,
        48000,
        24,
        2,
        "Environment & Ambience",
        "Urban",
        "Urban, Underground, Rumble, Low, Train, Dark",
        "Urban",
        "AMBSubw",
    );
    for i in 1..=3u8 {
        add(
            &format!("demo:plasma_{i}"),
            &format!("Plasma_Pulse_{i:02}"),
            SynthKind::PlasmaPulse(i),
            0.62,
            48000,
            24,
            2,
            "Sci-Fi & Tech",
            "Lasers",
            "Sci-Fi, Laser, Energy, Blaster, Pulse, Zap",
            "Lasers",
            "SCIFWeap",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:holo_{i}"),
            &format!("Holo_Panel_Open_{i:02}"),
            SynthKind::HoloOpen(i),
            0.85,
            48000,
            24,
            2,
            "Sci-Fi & Tech",
            "Interface",
            "Sci-Fi, Hologram, Tech, UI, Futuristic, Sweep",
            "Interface",
            "SCIFUi",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:warp_{i}"),
            &format!("Warp_Core_Charge_{i:02}"),
            SynthKind::WarpCharge(i),
            1.55,
            48000,
            24,
            2,
            "Sci-Fi & Tech",
            "Engines",
            "Sci-Fi, Engine, Charge, Riser, Power, Space",
            "Engines",
            "SCIFVeh",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:heal_{i}"),
            &format!("Revive_Heal_Shimmer_{i:02}"),
            SynthKind::HealShimmer(i),
            1.35,
            48000,
            24,
            2,
            "Magic & Fantasy",
            "Spells",
            "Magic, Heal, Revive, Sparkle, Fantasy, Buff",
            "Spells",
            "MAGCSpll",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:fire_{i}"),
            &format!("Fireball_Cast_{i:02}"),
            SynthKind::FireballCast(i),
            1.15,
            48000,
            24,
            2,
            "Magic & Fantasy",
            "Spells",
            "Magic, Fire, Flame, Whoosh, Cast, Fantasy",
            "Spells",
            "FIREWhsh",
        );
    }
    for i in 1..=2u8 {
        add(
            &format!("demo:potion_{i}"),
            &format!("Drink_Potion_{i:02}"),
            SynthKind::PotionDrink(i),
            0.95,
            44100,
            16,
            2,
            "Magic & Fantasy",
            "Items",
            "Fantasy, Potion, Liquid, Gulp, Drink, Bubble",
            "Items",
            "LIQDPour",
        );
    }

    items
}

#[cfg(test)]
mod search_scope_tests {
    use super::*;

    fn item() -> SoundItem {
        SoundItem {
            id: "t".to_string(),
            name: "Big Explosion".to_string(),
            file_path: None,
            synth_kind: None,
            duration_secs: 2.0,
            sample_rate: 48000,
            bit_depth: 24,
            channels: 2,
            pack_name: "p".to_string(),
            subfolder: "s".to_string(),
            library_path: "lib".to_string(),
            description: "A huge blast outdoors".to_string(),
            category: "Explosions".to_string(),
            ucs_code: "EXPL".to_string(),
            file_format: "wav".to_string(),
            is_local_disk: false,
            metadata: SoundMetadata::default(),
        }
    }

    #[test]
    fn hay_respects_scope() {
        let s = item();
        assert!(build_search_hay(&s, SearchIn::AllColumns).contains("explosions"));
        assert!(build_search_hay(&s, SearchIn::Name).contains("big"));
        assert!(!build_search_hay(&s, SearchIn::Name).contains("blast"));
        assert!(!build_search_hay(&s, SearchIn::UcsCode).contains("big"));
    }

    #[test]
    fn whole_word_matching() {
        let hay = "big explosion outdoors";
        assert!(whole_word_contains(hay, "big"));
        assert!(!whole_word_contains(hay, "bi"));
        assert!(whole_word_contains(hay, "explosion outdoors"));
        assert!(!whole_word_contains(hay, "explosion indoor"));
        assert!(whole_word_contains(hay, "  "));
    }

    #[test]
    fn comma_lists_trim_and_drop_empty() {
        assert_eq!(split_comma_list("Boom, Bang ,"), vec!["boom", "bang"]);
        assert!(split_comma_list(" ,, ").is_empty());
    }
}

#[cfg(test)]
mod column_tests {
    use super::*;

    #[test]
    fn set_is_noop_when_unchanged_and_keeps_custom_order() {
        let mut c = ColumnVisibility::default();
        c.move_to(FileColumn::Category, 0);
        let before = c.shown.clone();
        for col in FileColumn::ALL {
            let on = c.has(col);
            c.set(col, on);
        }
        assert_eq!(c.shown, before);
        assert_eq!(c.shown[0], FileColumn::Category);
    }

    #[test]
    fn enabling_inserts_in_model_order_by_default() {
        let mut c = ColumnVisibility::default();
        c.set(FileColumn::Take, true);
        let i = c.shown.iter().position(|x| *x == FileColumn::Take).unwrap();
        assert_eq!(c.shown[i - 1], FileColumn::Description);
        c.set(FileColumn::Take, false);
        assert!(!c.has(FileColumn::Take));
    }

    #[test]
    fn width_defaults_clamps_and_resets() {
        let mut c = ColumnVisibility::default();
        assert_eq!(c.width(FileColumn::Name), FileColumn::Name.default_width());
        c.set_width(FileColumn::Name, 5.0);
        assert_eq!(c.width(FileColumn::Name), ColumnVisibility::MIN_WIDTH);
        c.set_width(FileColumn::Name, 300.0);
        assert_eq!(c.width(FileColumn::Name), 300.0);
        c.reset_widths();
        assert_eq!(c.width(FileColumn::Name), FileColumn::Name.default_width());
    }

    #[test]
    fn old_saves_without_widths_still_load() {
        let c: ColumnVisibility = serde_json::from_str(r#"{"shown":["Name","Duration"]}"#).unwrap();
        assert_eq!(c.shown.len(), 2);
        assert!(c.widths.is_empty());
    }
}

/// Validate a new file stem typed in the rename dialog.
pub fn validate_file_stem(stem: &str) -> Result<(), &'static str> {
    let t = stem.trim();
    if t.is_empty() {
        return Err("Name cannot be empty");
    }
    if t.ends_with('.')
        || t.chars()
            .any(|c| "\\/:*?\"<>|".contains(c) || c.is_control())
    {
        return Err("Name contains characters a file name cannot have");
    }
    Ok(())
}

#[cfg(test)]
mod stem_tests {
    use super::*;

    #[test]
    fn stems() {
        assert!(validate_file_stem("door slam 01").is_ok());
        assert!(validate_file_stem("  ").is_err());
        assert!(validate_file_stem("a/b").is_err());
        assert!(validate_file_stem("a?b").is_err());
        assert!(validate_file_stem("end.").is_err());
    }
}

#[cfg(test)]
mod channel_routing_tests {
    use super::*;

    #[test]
    fn default_is_identity() {
        let r = ChannelRouting::default();
        assert!(r.is_identity());
        assert_eq!(r.apply([0.25, -0.5]), [0.25, -0.5]);
    }

    #[test]
    fn swap_both_and_off() {
        let swap = ChannelRouting {
            left: RouteTarget::Right,
            right: RouteTarget::Left,
        };
        assert_eq!(swap.apply([1.0, 2.0]), [2.0, 1.0]);
        let both = ChannelRouting {
            left: RouteTarget::Both,
            right: RouteTarget::Off,
        };
        assert_eq!(both.apply([1.0, 2.0]), [1.0, 1.0]);
        let sum = ChannelRouting {
            left: RouteTarget::Left,
            right: RouteTarget::Left,
        };
        assert_eq!(sum.apply([1.0, 2.0]), [3.0, 0.0]);
    }
}
