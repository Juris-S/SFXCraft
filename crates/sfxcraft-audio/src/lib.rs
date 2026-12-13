use serde::{Deserialize, Serialize};
use sfxcraft_core::{ChannelMode, ChannelRouting, SoundItem, SoundMetadata};

#[cfg(not(target_arch = "wasm32"))]
mod metadata;

/// Bump when the scanner starts extracting more per-file data; cached entries with an
/// older value are re-probed once on the next scan.
pub const SCAN_DATA_VERSION: u8 = 1;
use sfxcraft_dsp::{synthesize_sound, DecodedAudio};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One indexed audio file: the probed [`SoundItem`] plus the stat data used to
/// detect changes on the next scan.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedEntry {
    pub path: PathBuf,
    pub mtime_ns: u128,
    pub len: u64,
    pub item: SoundItem,
    /// [`SCAN_DATA_VERSION`] this entry was probed with (0 for pre-metadata caches).
    #[serde(default)]
    pub data_version: u8,
}

/// Previous scan results keyed by file path.
pub type ScanCache = HashMap<PathBuf, CachedEntry>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub backend: String,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginFormat {
    Clap,
    Vst3,
    AudioUnit,
}

impl PluginFormat {
    pub fn label(&self) -> &'static str {
        match self {
            PluginFormat::Clap => "CLAP",
            PluginFormat::Vst3 => "VST3",
            PluginFormat::AudioUnit => "Audio Unit",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscoveredPlugin {
    pub name: String,
    pub format: PluginFormat,
    pub path: PathBuf,
    pub enabled: bool,
}

pub fn platform_audio_backend_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "WASAPI (CPAL)"
    }
    #[cfg(target_os = "macos")]
    {
        "CoreAudio (CPAL)"
    }
    #[cfg(target_os = "linux")]
    {
        "ALSA (CPAL)"
    }
    #[cfg(target_arch = "wasm32")]
    {
        "WebAudio"
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_arch = "wasm32"
    )))]
    {
        "CPAL"
    }
}

pub fn enumerate_output_devices() -> Vec<AudioDeviceInfo> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use cpal::traits::{DeviceTrait, HostTrait};
        let host = cpal::default_host();
        let backend = platform_audio_backend_name().to_string();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();
        let mut out = Vec::new();
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                if let Ok(name) = d.name() {
                    out.push(AudioDeviceInfo {
                        is_default: name == default_name,
                        name,
                        backend: backend.clone(),
                    });
                }
            }
        }
        if out.is_empty() {
            out.push(AudioDeviceInfo {
                name: "Default System Output".to_string(),
                backend,
                is_default: true,
            });
        }
        out
    }
    #[cfg(target_arch = "wasm32")]
    {
        vec![AudioDeviceInfo {
            name: "WebAudio Default Output".to_string(),
            backend: "WebAudio".to_string(),
            is_default: true,
        }]
    }
}

/// Scans standard OS plugin directories for CLAP, VST3, and Audio Unit bundles.
pub fn scan_installed_plugins() -> Vec<DiscoveredPlugin> {
    let mut found = Vec::new();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut dirs: Vec<(PathBuf, PluginFormat, &str)> = Vec::new();
        #[cfg(target_os = "windows")]
        {
            dirs.push((
                PathBuf::from(r"C:\Program Files\Common Files\CLAP"),
                PluginFormat::Clap,
                "clap",
            ));
            dirs.push((
                PathBuf::from(r"C:\Program Files\Common Files\VST3"),
                PluginFormat::Vst3,
                "vst3",
            ));
        }
        #[cfg(target_os = "macos")]
        {
            dirs.push((
                PathBuf::from("/Library/Audio/Plug-Ins/CLAP"),
                PluginFormat::Clap,
                "clap",
            ));
            dirs.push((
                PathBuf::from("/Library/Audio/Plug-Ins/VST3"),
                PluginFormat::Vst3,
                "vst3",
            ));
            dirs.push((
                PathBuf::from("/Library/Audio/Plug-Ins/Components"),
                PluginFormat::AudioUnit,
                "component",
            ));
        }
        #[cfg(target_os = "linux")]
        {
            dirs.push((PathBuf::from("/usr/lib/clap"), PluginFormat::Clap, "clap"));
            dirs.push((PathBuf::from("/usr/lib/vst3"), PluginFormat::Vst3, "vst3"));
        }

        for (dir, fmt, ext) in dirs {
            if !dir.exists() {
                continue;
            }
            for entry in walkdir::WalkDir::new(&dir)
                .max_depth(2)
                .into_iter()
                .flatten()
            {
                let p = entry.path();
                if p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case(ext))
                    .unwrap_or(false)
                {
                    let name = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Plugin")
                        .to_string();
                    found.push(DiscoveredPlugin {
                        name,
                        format: fmt,
                        path: p.to_path_buf(),
                        enabled: false,
                    });
                    if found.len() >= 64 {
                        break;
                    }
                }
            }
        }
    }
    found
}

#[cfg(not(target_arch = "wasm32"))]
mod native_engine {
    use super::*;
    use rayon::prelude::*;
    use rodio::{buffer::SamplesBuffer, Decoder, OutputStream, OutputStreamHandle, Sink, Source};
    use std::fs::File;
    use std::io::BufReader;
    use std::time::Instant;
    use walkdir::WalkDir;

    // (duration_secs, sample_rate, bit_depth, channels), read from file headers only.
    fn probe_audio_file(path: &Path, ext: &str) -> Option<(f32, u32, u16, u16)> {
        match ext {
            "wav" => probe_wav(path),
            "flac" => probe_flac(path),
            "mp3" => probe_mp3(path),
            "ogg" => probe_ogg(path),
            _ => None,
        }
    }

    fn probe_wav(path: &Path) -> Option<(f32, u32, u16, u16)> {
        let reader = hound::WavReader::open(path).ok()?;
        let spec = reader.spec();
        let duration = reader.duration() as f32 / spec.sample_rate.max(1) as f32;
        Some((
            duration,
            spec.sample_rate,
            spec.bits_per_sample,
            spec.channels,
        ))
    }

    fn probe_flac(path: &Path) -> Option<(f32, u32, u16, u16)> {
        let reader = claxon::FlacReader::open(path).ok()?;
        let info = reader.streaminfo();
        let sample_rate = info.sample_rate;
        let samples = info.samples?;
        Some((
            samples as f32 / sample_rate.max(1) as f32,
            sample_rate,
            info.bits_per_sample as u16,
            info.channels as u16,
        ))
    }

    fn probe_mp3(path: &Path) -> Option<(f32, u32, u16, u16)> {
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let source = File::open(path).ok()?;
        let mss = MediaSourceStream::new(Box::new(source), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("mp3");
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .ok()?;
        let params = &probed.format.default_track()?.codec_params;
        let sample_rate = params.sample_rate?;
        let frames = params.n_frames?;
        Some((
            frames as f32 / sample_rate.max(1) as f32,
            sample_rate,
            16,
            params.channels.map(|c| c.count() as u16).unwrap_or(2),
        ))
    }

    fn probe_ogg(path: &Path) -> Option<(f32, u32, u16, u16)> {
        let reader =
            lewton::inside_ogg::OggStreamReader::new(BufReader::new(File::open(path).ok()?))
                .ok()?;
        let sample_rate = reader.ident_hdr.audio_sample_rate;
        let channels = reader.ident_hdr.audio_channels;
        // shortcut: reads the last Ogg page granule, so chained streams report only their last stream
        let samples = ogg_last_page_granule(path)?;
        Some((
            samples as f32 / sample_rate.max(1) as f32,
            sample_rate,
            16,
            channels as u16,
        ))
    }

    fn ogg_last_page_granule(path: &Path) -> Option<u64> {
        use std::io::{Read, Seek, SeekFrom};

        let mut file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        let tail = len.min(64 * 1024) as usize;
        let mut buf = vec![0u8; tail];
        file.seek(SeekFrom::Start(len - tail as u64)).ok()?;
        file.read_exact(&mut buf).ok()?;

        let mut granule = None;
        let mut i = 0;
        while i + 27 <= buf.len() {
            if &buf[i..i + 4] != b"OggS" {
                i += 1;
                continue;
            }
            let g = u64::from_le_bytes(buf[i + 6..i + 14].try_into().ok()?);
            let segments = buf[i + 26] as usize;
            let table_end = i + 27 + segments;
            if table_end > buf.len() {
                break;
            }
            let body: usize = buf[i + 27..table_end].iter().map(|s| *s as usize).sum();
            granule = Some(g);
            i = table_end + body;
        }
        granule
    }

    pub struct AudioEngine {
        _stream: Option<OutputStream>,
        handle: Option<OutputStreamHandle>,
        sink: Option<Sink>,
        pub devices: Vec<AudioDeviceInfo>,
        pub device_name: String,
        pub plugins: Vec<DiscoveredPlugin>,
        pub is_playing: bool,
        pub play_started_at: Option<Instant>,
        pub play_start_norm: f32,
        pub play_end_norm: f32,
        pub play_duration_secs: f32,
        pub current_playhead_norm: f32,
        pub looping: bool,
    }

    impl Default for AudioEngine {
        fn default() -> Self {
            Self::new()
        }
    }

    impl AudioEngine {
        pub fn new() -> Self {
            let devices = enumerate_output_devices();
            let device_name = devices
                .iter()
                .find(|d| d.is_default)
                .or_else(|| devices.first())
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "Default System Output".to_string());
            let plugins = scan_installed_plugins();

            match OutputStream::try_default() {
                Ok((stream, handle)) => Self {
                    _stream: Some(stream),
                    handle: Some(handle),
                    sink: None,
                    devices,
                    device_name,
                    plugins,
                    is_playing: false,
                    play_started_at: None,
                    play_start_norm: 0.0,
                    play_end_norm: 1.0,
                    play_duration_secs: 0.0,
                    current_playhead_norm: 0.0,
                    looping: false,
                },
                Err(_) => Self {
                    _stream: None,
                    handle: None,
                    sink: None,
                    devices,
                    device_name: "No audio output device detected".to_string(),
                    plugins,
                    is_playing: false,
                    play_started_at: None,
                    play_start_norm: 0.0,
                    play_end_norm: 1.0,
                    play_duration_secs: 0.0,
                    current_playhead_norm: 0.0,
                    looping: false,
                },
            }
        }

        pub fn stop(&mut self) {
            if let Some(sink) = self.sink.take() {
                sink.stop();
            }
            self.is_playing = false;
            self.play_started_at = None;
        }

        #[allow(clippy::too_many_arguments)]
        pub fn play_processed(
            &mut self,
            source: &DecodedAudio,
            sel_start_norm: f32,
            sel_end_norm: f32,
            pitch_semitones: f32,
            gain_db: f32,
            reverse: bool,
            channel_mode: ChannelMode,
            routing: ChannelRouting,
            looping: bool,
        ) {
            self.stop();
            let processed = source.process_region(
                sel_start_norm,
                sel_end_norm,
                pitch_semitones,
                gain_db,
                reverse,
                channel_mode,
                routing,
                None,
            );
            let dur = processed.duration_secs().max(0.01);
            self.play_start_norm = sel_start_norm.min(sel_end_norm).clamp(0.0, 0.99);
            self.play_end_norm = sel_start_norm
                .max(sel_end_norm)
                .clamp(self.play_start_norm + 0.005, 1.0);
            self.play_duration_secs = dur;
            self.current_playhead_norm = self.play_start_norm;
            self.looping = looping;
            self.play_started_at = Some(Instant::now());
            self.is_playing = true;

            if let Some(handle) = &self.handle {
                if let Ok(sink) = Sink::try_new(handle) {
                    let buf = SamplesBuffer::new(
                        processed.channels,
                        processed.sample_rate,
                        processed.samples,
                    );
                    if looping {
                        sink.append(buf.repeat_infinite());
                    } else {
                        sink.append(buf);
                    }
                    sink.play();
                    self.sink = Some(sink);
                }
            }
        }

        pub fn tick(&mut self) -> bool {
            if !self.is_playing {
                return false;
            }
            let Some(started) = self.play_started_at else {
                self.is_playing = false;
                return false;
            };
            let elapsed = started.elapsed().as_secs_f32();
            let span = (self.play_end_norm - self.play_start_norm).max(0.001);
            if self.play_duration_secs <= 0.001 {
                self.is_playing = false;
                return true;
            }
            if self.looping {
                let frac = (elapsed % self.play_duration_secs) / self.play_duration_secs;
                self.current_playhead_norm = self.play_start_norm + frac * span;
                false
            } else if elapsed >= self.play_duration_secs {
                self.current_playhead_norm = self.play_start_norm;
                self.is_playing = false;
                self.play_started_at = None;
                self.sink = None;
                true
            } else {
                let frac = (elapsed / self.play_duration_secs).clamp(0.0, 1.0);
                self.current_playhead_norm = self.play_start_norm + frac * span;
                false
            }
        }
    }

    pub fn decode_sound_item(item: &SoundItem) -> Result<DecodedAudio, String> {
        if let Some(kind) = &item.synth_kind {
            return Ok(synthesize_sound(kind, item.sample_rate));
        }
        let Some(path) = &item.file_path else {
            return Err("Sound has no file path or synthesizer source".to_string());
        };
        let file =
            File::open(path).map_err(|e| format!("Failed to open {}: {}", path.display(), e))?;
        let decoder = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("Failed to decode {}: {}", path.display(), e))?;
        let sample_rate = decoder.sample_rate();
        let channels = decoder.channels();
        let samples: Vec<f32> = decoder.convert_samples::<f32>().collect();
        Ok(DecodedAudio {
            samples,
            sample_rate,
            channels,
        })
    }

    pub fn scan_local_folder(root: &Path) -> Vec<SoundItem> {
        scan_local_folder_cached(root, &ScanCache::new()).0
    }

    /// Incremental scan: files whose mtime and size match `prev` reuse their cached
    /// item; only new or changed files have their headers probed. The returned cache
    /// holds exactly the files found on disk, so deleted files drop out.
    pub fn scan_local_folder_cached(root: &Path, prev: &ScanCache) -> (Vec<SoundItem>, ScanCache) {
        let pack_name = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Folder")
            .to_string();

        let paths: Vec<PathBuf> = WalkDir::new(root)
            .max_depth(6)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| {
                        matches!(
                            e.to_ascii_lowercase().as_str(),
                            "wav" | "ogg" | "mp3" | "flac"
                        )
                    })
                    .unwrap_or(false)
            })
            .collect();

        let entries: Vec<CachedEntry> = paths
            .par_iter()
            .map(|path| {
                let (mtime_ns, len) = file_stamp(path);
                if let Some(hit) = prev.get(path) {
                    if hit.mtime_ns == mtime_ns
                        && hit.len == len
                        && hit.data_version == SCAN_DATA_VERSION
                    {
                        return hit.clone();
                    }
                }
                CachedEntry {
                    path: path.clone(),
                    mtime_ns,
                    len,
                    item: probe_sound_item(root, &pack_name, path),
                    data_version: SCAN_DATA_VERSION,
                }
            })
            .collect();

        let items = entries.iter().map(|e| e.item.clone()).collect();
        let cache = entries.into_iter().map(|e| (e.path.clone(), e)).collect();
        (items, cache)
    }

    fn file_stamp(path: &Path) -> (u128, u64) {
        std::fs::metadata(path)
            .map(|m| {
                let mtime = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                (mtime, m.len())
            })
            .unwrap_or((0, 0))
    }

    fn probe_sound_item(root: &Path, pack_name: &str, path: &Path) -> SoundItem {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("wav")
            .to_ascii_lowercase();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Audio")
            .to_string();
        let rel_parent = path
            .parent()
            .and_then(|p| p.strip_prefix(root).ok())
            .and_then(|p| p.to_str())
            .unwrap_or("")
            .replace('\\', "/");
        let subfolder = if rel_parent.is_empty() {
            "Root".to_string()
        } else {
            rel_parent
        };
        let category = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Local")
            .to_string();

        let (dur, sr, bd, ch) = probe_audio_file(path, &ext).unwrap_or((2.0, 44100, 16, 2));
        let metadata = read_embedded_metadata(path, &ext);
        let description = [
            &metadata.bext_description,
            &metadata.user_comment,
            &metadata.comment,
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .cloned()
        .unwrap_or_default();
        let category = if metadata.category.is_empty() {
            category
        } else {
            metadata.category.clone()
        };
        let ucs_code = if is_ucs_cat_id(&metadata.cat_id) {
            metadata.cat_id.clone()
        } else {
            "LOCAL".to_string()
        };

        SoundItem {
            id: format!("file:{}", path.display()),
            name: stem,
            file_path: Some(path.to_path_buf()),
            synth_kind: None,
            duration_secs: dur,
            sample_rate: sr,
            bit_depth: bd,
            channels: ch,
            pack_name: pack_name.to_string(),
            subfolder: subfolder.clone(),
            library_path: format!("{}/{}", pack_name, subfolder),
            description,
            category,
            ucs_code,
            file_format: ext,
            is_local_disk: true,
            metadata,
        }
    }

    /// Embedded metadata (BWF/iXML/INFO/ID3/Vorbis). Never fails; unreadable tags are empty.
    pub fn read_embedded_metadata(path: &Path, ext: &str) -> SoundMetadata {
        super::metadata::read(path, ext)
    }

    /// True for a UCS CatID shape such as `DOORWood`: ASCII letters only, an upper-case
    /// category prefix, at least one lower-case letter in the subcategory part.
    pub fn is_ucs_cat_id(s: &str) -> bool {
        s.len() >= 5
            && s.len() <= 40
            && s.bytes().all(|b| b.is_ascii_alphabetic())
            && s.bytes().take(2).all(|b| b.is_ascii_uppercase())
            && s.bytes().any(|b| b.is_ascii_lowercase())
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm_engine {
    use super::*;

    pub struct AudioEngine {
        pub devices: Vec<AudioDeviceInfo>,
        pub device_name: String,
        pub plugins: Vec<DiscoveredPlugin>,
        pub is_playing: bool,
        pub current_playhead_norm: f32,
        pub looping: bool,
    }

    impl Default for AudioEngine {
        fn default() -> Self {
            Self::new()
        }
    }

    impl AudioEngine {
        pub fn new() -> Self {
            Self {
                devices: enumerate_output_devices(),
                device_name: "WebAudio Default Output".to_string(),
                plugins: Vec::new(),
                is_playing: false,
                current_playhead_norm: 0.0,
                looping: false,
            }
        }
        pub fn stop(&mut self) {
            self.is_playing = false;
        }
        #[allow(clippy::too_many_arguments)]
        pub fn play_processed(
            &mut self,
            _source: &DecodedAudio,
            sel_start_norm: f32,
            _sel_end_norm: f32,
            _pitch_semitones: f32,
            _gain_db: f32,
            _reverse: bool,
            _channel_mode: ChannelMode,
            _routing: ChannelRouting,
            looping: bool,
        ) {
            self.current_playhead_norm = sel_start_norm;
            self.looping = looping;
            self.is_playing = true;
        }
        pub fn tick(&mut self) -> bool {
            false
        }
    }

    pub fn decode_sound_item(item: &SoundItem) -> Result<DecodedAudio, String> {
        if let Some(kind) = &item.synth_kind {
            return Ok(synthesize_sound(kind, item.sample_rate));
        }
        Err("Local disk files unavailable in WASM sandbox".to_string())
    }

    pub fn scan_local_folder(_root: &Path) -> Vec<SoundItem> {
        Vec::new()
    }

    pub fn read_embedded_metadata(_path: &Path, _ext: &str) -> SoundMetadata {
        SoundMetadata::default()
    }

    pub fn is_ucs_cat_id(_s: &str) -> bool {
        false
    }

    pub fn scan_local_folder_cached(
        _root: &Path,
        _prev: &ScanCache,
    ) -> (Vec<SoundItem>, ScanCache) {
        (Vec::new(), ScanCache::new())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native_engine::*;
#[cfg(target_arch = "wasm32")]
pub use wasm_engine::*;
