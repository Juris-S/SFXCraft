//! Background library indexing: folder scans run off the UI thread and results are
//! cached on disk (`sfxcraft_index.json`), so launch shows the previous index at once
//! and only new or changed files are re-probed.

use super::{SFXCraftApp, RADIUS_MD};
use egui::{CornerRadius, Frame, Id, Margin, RichText, Stroke, Vec2};
use sfxcraft_audio::{scan_local_folder_cached, CachedEntry, ScanCache};
use sfxcraft_core::SoundItem;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

pub struct IndexResult {
    pub sounds: Vec<SoundItem>,
    pub cache: ScanCache,
    /// Configured folders that no longer exist on disk.
    pub missing: Vec<PathBuf>,
}

fn index_file_path() -> PathBuf {
    let mut p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    p.pop();
    p.push("sfxcraft_index.json");
    p
}

pub fn load_index() -> ScanCache {
    std::fs::read_to_string(index_file_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<CachedEntry>>(&s).ok())
        .map(|v| v.into_iter().map(|e| (e.path.clone(), e)).collect())
        .unwrap_or_default()
}

fn save_index(cache: &ScanCache) {
    let entries: Vec<&CachedEntry> = cache.values().collect();
    if let Ok(json) = serde_json::to_string(&entries) {
        let _ = std::fs::write(index_file_path(), json);
    }
}

/// Cached items that live under one of `folders`, in folder order, without touching disk.
pub fn cached_sounds(cache: &ScanCache, folders: &[PathBuf]) -> Vec<SoundItem> {
    let mut out = Vec::new();
    for folder in folders {
        let mut under: Vec<&CachedEntry> = cache
            .values()
            .filter(|e| e.path.starts_with(folder))
            .collect();
        under.sort_by(|a, b| a.path.cmp(&b.path));
        out.extend(under.into_iter().map(|e| e.item.clone()));
    }
    dedupe_by_id(&mut out);
    out
}

/// Overlapping roots reach the same file twice; keep the first occurrence of each id.
fn dedupe_by_id(sounds: &mut Vec<SoundItem>) {
    let mut seen = std::collections::HashSet::new();
    sounds.retain(|s| seen.insert(s.id.clone()));
}

fn run_scan(folders: &[PathBuf], prev: &ScanCache) -> IndexResult {
    let mut sounds = Vec::new();
    let mut cache = ScanCache::new();
    let mut missing = Vec::new();
    for folder in folders {
        if Path::new(folder).exists() {
            let (items, c) = scan_local_folder_cached(folder, prev);
            sounds.extend(items);
            cache.extend(c);
        } else {
            missing.push(folder.clone());
        }
    }
    dedupe_by_id(&mut sounds);
    IndexResult {
        sounds,
        cache,
        missing,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_scan(
    ctx: &egui::Context,
    folders: Vec<PathBuf>,
    prev: ScanCache,
) -> Receiver<IndexResult> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(run_scan(&folders, &prev));
        ctx.request_repaint();
    });
    rx
}

#[cfg(target_arch = "wasm32")]
fn spawn_scan(
    _ctx: &egui::Context,
    folders: Vec<PathBuf>,
    prev: ScanCache,
) -> Receiver<IndexResult> {
    let (tx, rx) = channel();
    let _ = tx.send(run_scan(&folders, &prev));
    rx
}

impl SFXCraftApp {
    /// Ask for a (re)scan of the configured folders; picked up by `poll_index`.
    pub fn request_index(&mut self, announce: bool) {
        self.index_wanted = true;
        self.index_announce |= announce;
    }

    pub fn is_indexing(&self) -> bool {
        self.index_rx.is_some() || self.index_wanted
    }

    /// Per-frame: start a wanted scan (one at a time) and apply a finished one.
    pub fn poll_index(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(rx) = &self.index_rx {
            if let Ok(result) = rx.try_recv() {
                self.index_rx = None;
                self.apply_index(result, now);
            }
        }
        if self.index_rx.is_none() && self.index_wanted && !self.local_folders.is_empty() {
            self.index_wanted = false;
            self.index_rx = Some(spawn_scan(
                ctx,
                self.local_folders.clone(),
                self.index_cache.clone(),
            ));
        } else if self.local_folders.is_empty() {
            self.index_wanted = false;
        }
        if self.is_indexing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn apply_index(&mut self, result: IndexResult, now: f64) {
        // Last folder removed while a scan was in flight: its results are stale.
        if self.local_folders.is_empty() {
            return;
        }
        self.index_cache = result.cache;
        // Missing folders: one warning each; folders that came back drop their alert.
        self.alerts.retain(|a| {
            !a.key.starts_with("missing:")
                || result
                    .missing
                    .iter()
                    .any(|m| a.key == super::alerts::missing_key(m))
        });
        for m in &result.missing {
            self.push_alert(
                super::alerts::AlertLevel::Warning,
                super::alerts::missing_key(m),
                format!(
                    "Library folder not found: {} (its sounds are hidden until it is back)",
                    m.display()
                ),
            );
        }
        if self.screenshot_path.is_none() {
            save_index(&self.index_cache);
        }
        // A newer scan is already queued (folders changed): keep the cache, wait for it.
        if self.index_wanted {
            return;
        }
        self.sounds = result.sounds;
        for s in &self.sounds {
            self.enabled_packs
                .entry(s.pack_name.clone())
                .or_insert(true);
        }
        if self.selected_sound_id.is_none() {
            if let Some(first) = self.sounds.first().map(|s| s.id.clone()) {
                self.select_sound(&first, false);
            }
        }
        if std::mem::take(&mut self.index_announce) {
            self.set_toast(format!("Library synced: {} sounds", self.sounds.len()), now);
        }
    }

    pub fn render_index_indicator(&self, ctx: &egui::Context) {
        if !self.is_indexing() {
            return;
        }
        let t = self.tokens();
        egui::Area::new(Id::new("index_indicator"))
            .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(12.0, -12.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(t.bg_toast)
                    .corner_radius(CornerRadius::from(RADIUS_MD))
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(12.0));
                            ui.label(
                                RichText::new("Indexing library...")
                                    .color(t.text_primary)
                                    .size(super::FONT_BODY),
                            );
                        });
                    });
            });
    }
}
