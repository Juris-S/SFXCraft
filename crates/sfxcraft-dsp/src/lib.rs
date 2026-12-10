use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sfxcraft_core::{ChannelMode, ChannelRouting, SynthKind};
use std::f32::consts::TAU;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Clone, Debug)]
pub struct WaveformData {
    pub peaks: Vec<(f32, f32)>,
    pub spectrogram: Vec<Vec<f32>>,
    pub first_transient_norm: f32,
}

/// MIDI event representation for pitched auditioning and velocity-scaled playback.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MidiNoteEvent {
    pub channel: u8,
    pub note: u8,     // Middle C = 60
    pub velocity: u8, // 0..=127
}

impl MidiNoteEvent {
    pub fn semitone_offset_from_c4(&self) -> f32 {
        self.note as f32 - 60.0
    }

    pub fn velocity_gain_db(&self) -> f32 {
        let v = (self.velocity.max(1) as f32) / 127.0;
        20.0 * v.log10()
    }
}

/// Stereo mixer bus for layering multiple clips with per-bus gain and soft clipping.
pub fn mix_stereo_buffers(buffers: &[(&DecodedAudio, f32)], sample_rate: u32) -> DecodedAudio {
    let max_frames = buffers
        .iter()
        .map(|(b, _)| b.frame_count())
        .max()
        .unwrap_or(0);
    let mut mixed = vec![0.0f32; max_frames * 2];
    for (buf, gain) in buffers {
        let ch = buf.channels.max(1) as usize;
        for f in 0..buf.frame_count() {
            let l = buf.samples[f * ch];
            let r = if ch >= 2 { buf.samples[f * ch + 1] } else { l };
            mixed[f * 2] += l * gain;
            mixed[f * 2 + 1] += r * gain;
        }
    }
    for s in &mut mixed {
        *s = s.tanh();
    }
    DecodedAudio {
        samples: mixed,
        sample_rate,
        channels: 2,
    }
}

impl DecodedAudio {
    pub fn frame_count(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }

    pub fn duration_secs(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frame_count() as f32 / self.sample_rate as f32
        }
    }

    pub fn build_waveform(&self, num_bins: usize) -> WaveformData {
        let frames = self.frame_count();
        if frames == 0 || num_bins == 0 {
            return WaveformData {
                peaks: vec![(0.0, 0.0); num_bins.max(1)],
                spectrogram: vec![vec![0.0; 16]; 64],
                first_transient_norm: 0.0,
            };
        }

        let ch = self.channels as usize;
        let peaks: Vec<(f32, f32)> = (0..num_bins)
            .into_par_iter()
            .map(|b| {
                let start = (b * frames) / num_bins;
                let end = (((b + 1) * frames) / num_bins).max(start + 1).min(frames);
                let mut min_v = 0.0f32;
                let mut max_v = 0.0f32;
                for f in start..end {
                    let mut sum = 0.0f32;
                    for c in 0..ch {
                        sum += self.samples[f * ch + c];
                    }
                    let s = sum / ch as f32;
                    if s < min_v {
                        min_v = s;
                    }
                    if s > max_v {
                        max_v = s;
                    }
                }
                (min_v, max_v)
            })
            .collect();

        let global_peak = peaks
            .iter()
            .map(|(a, b)| a.abs().max(b.abs()))
            .fold(0.0f32, f32::max);
        let thresh = (global_peak * 0.12).max(0.01);
        let mut first_transient_norm = 0.0f32;
        for f in 0..frames {
            if self.samples[f * ch].abs() >= thresh {
                first_transient_norm = (f as f32 / frames as f32).clamp(0.0, 0.95);
                break;
            }
        }

        let cols = 72usize;
        let bands = 16usize;
        let sr = self.sample_rate.max(8000) as f32;
        let mut spectrogram: Vec<Vec<f32>> = (0..cols)
            .into_par_iter()
            .map(|col| {
                let center = (col * frames) / cols;
                let win = 128usize.min(frames);
                let start = center
                    .saturating_sub(win / 2)
                    .min(frames.saturating_sub(win));
                let mut row = vec![0.0f32; bands];
                for (band, slot) in row.iter_mut().enumerate() {
                    let t = band as f32 / (bands - 1) as f32;
                    let freq = 120.0 * (85.0f32).powf(t);
                    let omega = TAU * freq / sr;
                    let coeff = 2.0 * omega.cos();
                    let mut s1 = 0.0f32;
                    let mut s2 = 0.0f32;
                    for i in 0..win {
                        let x = self.samples[(start + i) * ch];
                        let s0 = x + coeff * s1 - s2;
                        s2 = s1;
                        s1 = s0;
                    }
                    let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0).sqrt() / win as f32;
                    *slot = (power * 12.0).ln_1p();
                }
                row
            })
            .collect();

        let max_e = spectrogram
            .iter()
            .flat_map(|r| r.iter())
            .copied()
            .fold(1e-6f32, f32::max);
        for col in &mut spectrogram {
            for val in col.iter_mut() {
                *val = (*val / max_e).clamp(0.0, 1.0);
            }
        }

        WaveformData {
            peaks,
            spectrogram,
            first_transient_norm,
        }
    }

    pub fn snap_zero_crossing(&self, norm: f32) -> f32 {
        let frames = self.frame_count();
        if frames < 4 {
            return norm.clamp(0.0, 1.0);
        }
        let ch = self.channels as usize;
        let target = (norm.clamp(0.0, 1.0) * (frames - 1) as f32) as usize;
        let radius = ((self.sample_rate as usize) / 70).clamp(16, 800);
        let lo = target.saturating_sub(radius);
        let hi = (target + radius).min(frames - 1);
        let mut best = target;
        let mut best_dist = usize::MAX;
        for f in lo..hi {
            let a = self.samples[f * ch];
            let b = self.samples[(f + 1) * ch];
            if (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0) {
                let d = target.abs_diff(f);
                if d < best_dist {
                    best_dist = d;
                    best = f;
                }
            }
        }
        best as f32 / (frames - 1) as f32
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_region(
        &self,
        sel_start_norm: f32,
        sel_end_norm: f32,
        pitch_semitones: f32,
        gain_db: f32,
        reverse: bool,
        channel_mode: ChannelMode,
        routing: ChannelRouting,
        normalize_target_db: Option<f32>,
    ) -> DecodedAudio {
        let frames = self.frame_count();
        if frames == 0 {
            return self.clone();
        }
        let ch = self.channels as usize;
        let s_norm = sel_start_norm.min(sel_end_norm).clamp(0.0, 0.99);
        let e_norm = sel_start_norm.max(sel_end_norm).clamp(s_norm + 0.005, 1.0);
        let start_f = (s_norm * frames as f32) as usize;
        let end_f = ((e_norm * frames as f32) as usize)
            .max(start_f + 1)
            .min(frames);

        let mut stereo: Vec<[f32; 2]> = Vec::with_capacity(end_f - start_f);
        for f in start_f..end_f {
            let l = self.samples[f * ch];
            let r = if ch >= 2 { self.samples[f * ch + 1] } else { l };
            let pair = match channel_mode {
                ChannelMode::Stereo => [l, r],
                ChannelMode::LeftOnly => [l, l],
                ChannelMode::RightOnly => [r, r],
                ChannelMode::MonoSum => {
                    let m = 0.5 * (l + r);
                    [m, m]
                }
                ChannelMode::SwapStereo => [r, l],
            };
            stereo.push(routing.apply(pair));
        }

        if reverse {
            stereo.reverse();
        }

        let rate = 2.0f32.powf(pitch_semitones / 12.0).clamp(0.25, 4.0);
        let out_frames = ((stereo.len() as f32 / rate).round() as usize).max(1);
        let mut resampled: Vec<[f32; 2]> = Vec::with_capacity(out_frames);
        for i in 0..out_frames {
            let pos = i as f32 * rate;
            let idx = (pos as usize).min(stereo.len() - 1);
            let next = (idx + 1).min(stereo.len() - 1);
            let frac = pos - idx as f32;
            let l = stereo[idx][0] * (1.0 - frac) + stereo[next][0] * frac;
            let r = stereo[idx][1] * (1.0 - frac) + stereo[next][1] * frac;
            resampled.push([l, r]);
        }

        let fade_len = ((self.sample_rate as f32 * 0.004) as usize).min(resampled.len() / 4);
        for i in 0..fade_len {
            let k = i as f32 / fade_len.max(1) as f32;
            resampled[i][0] *= k;
            resampled[i][1] *= k;
            let j = resampled.len() - 1 - i;
            resampled[j][0] *= k;
            resampled[j][1] *= k;
        }

        let mut gain = 10.0f32.powf(gain_db / 20.0);
        if let Some(target_db) = normalize_target_db {
            let peak = resampled
                .iter()
                .map(|p| p[0].abs().max(p[1].abs()))
                .fold(0.0f32, f32::max);
            if peak > 1e-6 {
                gain = 10.0f32.powf(target_db / 20.0) / peak;
            }
        }

        let mut out = Vec::with_capacity(resampled.len() * 2);
        for [l, r] in resampled {
            out.push((l * gain).clamp(-1.0, 1.0));
            out.push((r * gain).clamp(-1.0, 1.0));
        }

        DecodedAudio {
            samples: out,
            sample_rate: self.sample_rate,
            channels: 2,
        }
    }
}

pub fn export_wav(audio: &DecodedAudio, path: &Path) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: audio.channels,
        sample_rate: audio.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|e| format!("Failed to create WAV {}: {}", path.display(), e))?;
    for &s in &audio.samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        writer
            .write_sample(clamped)
            .map_err(|e| format!("Write error: {}", e))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("Finalize error: {}", e))
}

fn lcg_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    let u = ((*seed >> 8) as f32) / (1u32 << 24) as f32;
    u * 2.0 - 1.0
}

pub fn synthesize_sound(kind: &SynthKind, sample_rate: u32) -> DecodedAudio {
    let sr = sample_rate as f32;
    let (dur, channels): (f32, u16) = match kind {
        SynthKind::UiButton(_) => (0.38, 1),
        SynthKind::UiCancel(_) => (0.42, 1),
        SynthKind::UiClick(_) => (0.24, 1),
        SynthKind::UiToggle(_) => (0.28, 1),
        SynthKind::CoinPickup(_) => (0.65, 2),
        SynthKind::PurchaseChime(_) => (0.95, 2),
        SynthKind::AlertPing(_) => (0.75, 2),
        SynthKind::LevelUp(_) => (1.45, 2),
        SynthKind::DaggerSwing(_) => (0.48, 2),
        SynthKind::SwordUnsheathe(_) => (0.92, 2),
        SynthKind::HeavyPunch(_) => (0.55, 2),
        SynthKind::ShieldBlock(_) => (0.72, 2),
        SynthKind::RainLoop => (2.4, 2),
        SynthKind::WindGust => (2.2, 2),
        SynthKind::ForestBirds => (2.1, 2),
        SynthKind::OceanWaves => (2.6, 2),
        SynthKind::CityHum => (2.2, 2),
        SynthKind::SubwayRumble => (2.4, 2),
        SynthKind::PlasmaPulse(_) => (0.62, 2),
        SynthKind::HoloOpen(_) => (0.85, 2),
        SynthKind::WarpCharge(_) => (1.55, 2),
        SynthKind::HealShimmer(_) => (1.35, 2),
        SynthKind::FireballCast(_) => (1.15, 2),
        SynthKind::PotionDrink(_) => (0.95, 2),
    };

    let frames = (dur * sr) as usize;
    let mut out = Vec::with_capacity(frames * channels as usize);
    let mut seed: u32 = 0x51A7_9001u32 ^ (frames as u32);
    let mut lp_l = 0.0f32;
    let mut lp_r = 0.0f32;
    let mut phase = 0.0f32;

    for i in 0..frames {
        let t = i as f32 / sr;
        let u = t / dur;
        let n1 = lcg_noise(&mut seed);
        let n2 = lcg_noise(&mut seed);

        let (l, r) = match *kind {
            SynthKind::UiButton(v) => {
                let base = 420.0 + v as f32 * 55.0;
                let freq = base * (1.0 + 0.45 * (-t * 28.0).exp());
                let env = (-t * 16.0).exp() * (t * 240.0).min(1.0);
                let s = ((TAU * freq * t).sin() * 0.7 + (TAU * freq * 2.0 * t).sin() * 0.25)
                    * env
                    * 0.75;
                (s, s)
            }
            SynthKind::UiCancel(v) => {
                let f0 = 520.0 + v as f32 * 30.0;
                let f1 = 270.0 + v as f32 * 18.0;
                let freq = if t < 0.11 { f0 } else { f1 };
                let env = (-t * 10.5).exp() * (t * 200.0).min(1.0);
                let s = ((TAU * freq * t).sin() * 0.65 + (TAU * freq * 1.5 * t).sin() * 0.2)
                    * env
                    * 0.7;
                (s, s)
            }
            SynthKind::UiClick(v) => {
                let freq = 950.0 + v as f32 * 180.0;
                let env = (-t * 42.0).exp();
                let s = ((TAU * freq * t).sin() * 0.5 + n1 * 0.35) * env * 0.75;
                (s, s)
            }
            SynthKind::UiToggle(v) => {
                let freq = 620.0 + v as f32 * 90.0 + t * 900.0;
                let env = (-t * 26.0).exp();
                let s = (TAU * freq * t).sin() * env * 0.65;
                (s, s)
            }
            SynthKind::CoinPickup(v) => {
                let f1 = 1180.0 + v as f32 * 70.0;
                let f2 = f1 * 1.334;
                let freq = if t < 0.085 { f1 } else { f2 };
                let env = (-t * 5.8).exp() * (t * 250.0).min(1.0);
                let shimmer = (TAU * freq * t).sin() * 0.65 + (TAU * freq * 2.0 * t).sin() * 0.25;
                (shimmer * env * 0.7, shimmer * env * 0.66)
            }
            SynthKind::PurchaseChime(v) => {
                let root = 523.25 * (1.0 + v as f32 * 0.06);
                let notes = [root, root * 1.25, root * 1.5, root * 2.0];
                let idx = ((t / 0.11) as usize).min(3);
                let local_t = t - idx as f32 * 0.11;
                let env = (-local_t * 4.5).exp() * (local_t * 160.0).min(1.0);
                let s = ((TAU * notes[idx] * t).sin() * 0.6
                    + (TAU * notes[idx] * 2.0 * t).sin() * 0.2)
                    * env
                    * 0.65;
                (s, s * 0.95)
            }
            SynthKind::AlertPing(v) => {
                let freq = 880.0 + v as f32 * 110.0;
                let env = (-t * 5.5).exp() * (1.0 + 0.15 * (TAU * 12.0 * t).sin());
                let s = ((TAU * freq * t).sin() * 0.7 + (TAU * freq * 3.0 * t).sin() * 0.15)
                    * env
                    * 0.6;
                (s, s)
            }
            SynthKind::LevelUp(v) => {
                let base = 440.0 + v as f32 * 40.0;
                let ratios = [1.0, 1.25, 1.5, 1.875, 2.0];
                let idx = ((t / 0.14) as usize).min(4);
                let env = (-(t - idx as f32 * 0.14).max(0.0) * 3.2).exp() * (1.0 - u).powf(0.4);
                let f = base * ratios[idx];
                let l = ((TAU * f * t).sin() * 0.5 + (TAU * f * 2.0 * t).sin() * 0.25) * env * 0.7;
                let r = ((TAU * (f * 1.004) * t).sin() * 0.5 + (TAU * f * 2.0 * t).sin() * 0.25)
                    * env
                    * 0.7;
                (l, r)
            }
            SynthKind::DaggerSwing(v) => {
                let sweep = (u * std::f32::consts::PI).sin().powf(1.5);
                let alpha = (0.08 + 0.28 * sweep + v as f32 * 0.03).clamp(0.02, 0.7);
                lp_l += alpha * (n1 - lp_l);
                lp_r += alpha * (n2 - lp_r);
                let whoosh = (n1 - lp_l) * sweep * 0.85;
                (
                    whoosh * (1.0 - u * 0.5),
                    (n2 - lp_r) * sweep * 0.85 * (0.5 + u * 0.5),
                )
            }
            SynthKind::SwordUnsheathe(v) => {
                let env = (t * 14.0).min(1.0) * (-t * 3.2).exp();
                let ring = (TAU * (2400.0 + v as f32 * 220.0 + t * 600.0) * t).sin() * 0.25
                    + (TAU * (3850.0 + v as f32 * 180.0) * t).sin() * 0.18;
                lp_l += 0.25 * (n1 - lp_l);
                let scrape = (n1 - lp_l) * 0.45 * (1.0 - u);
                (
                    (ring + scrape) * env * 0.8,
                    (ring * 0.9 + scrape) * env * 0.8,
                )
            }
            SynthKind::HeavyPunch(v) => {
                let freq = (135.0 + v as f32 * 15.0) * (-t * 14.0).exp() + 36.0;
                phase += TAU * freq / sr;
                let thump = phase.sin() * (-t * 9.0).exp();
                let crack = n1 * (-t * 32.0).exp() * 0.55;
                let s = (thump * 0.85 + crack).tanh() * 0.85;
                (s, s * 0.96)
            }
            SynthKind::ShieldBlock(v) => {
                let f1 = 480.0 + v as f32 * 60.0;
                let f2 = 1320.0 + v as f32 * 90.0;
                let env = (-t * 5.2).exp();
                let clang = ((TAU * f1 * t).sin() * 0.45
                    + (TAU * f2 * t).sin() * 0.35
                    + (TAU * f2 * 1.47 * t).sin() * 0.2)
                    * env;
                let hit = n1 * (-t * 45.0).exp() * 0.5;
                ((clang + hit) * 0.75, (clang * 0.92 + hit) * 0.75)
            }
            SynthKind::RainLoop => {
                lp_l += 0.14 * (n1 - lp_l);
                lp_r += 0.14 * (n2 - lp_r);
                let env = (u * 10.0).min(1.0) * ((1.0 - u) * 10.0).min(1.0);
                let drop = if (i % 3800) < 40 { n1 * 0.25 } else { 0.0 };
                (
                    (lp_l * 0.35 + n1 * 0.12 + drop) * env,
                    (lp_r * 0.35 + n2 * 0.12) * env,
                )
            }
            SynthKind::WindGust => {
                let swell = (u * std::f32::consts::PI).sin().powf(1.2);
                let alpha = 0.02 + 0.06 * swell;
                lp_l += alpha * (n1 - lp_l);
                lp_r += alpha * (n2 - lp_r);
                let whistle = (TAU * (310.0 + 90.0 * swell) * t).sin() * 0.08 * swell;
                (
                    (lp_l * 0.8 + whistle) * swell,
                    (lp_r * 0.8 - whistle * 0.6) * swell,
                )
            }
            SynthKind::ForestBirds => {
                lp_l += 0.03 * (n1 - lp_l);
                let chirp_t = t % 0.42;
                let chirp_env = if chirp_t < 0.12 {
                    (chirp_t / 0.12 * std::f32::consts::PI).sin()
                } else {
                    0.0
                };
                let f = 2600.0 + 950.0 * (TAU * 14.0 * chirp_t).sin();
                let chirp = (TAU * f * t).sin() * chirp_env * 0.35;
                (lp_l * 0.25 + chirp * 0.8, lp_l * 0.25 + chirp * 0.5)
            }
            SynthKind::OceanWaves => {
                let wave = 0.35 + 0.65 * (u * std::f32::consts::PI).sin().powf(1.4);
                lp_l += (0.04 + 0.08 * wave) * (n1 - lp_l);
                lp_r += (0.04 + 0.08 * wave) * (n2 - lp_r);
                (lp_l * wave * 0.85, lp_r * wave * 0.85)
            }
            SynthKind::CityHum => {
                lp_l += 0.025 * (n1 - lp_l);
                let hum = (TAU * 60.0 * t).sin() * 0.12 + (TAU * 120.0 * t).sin() * 0.06;
                let env = (u * 8.0).min(1.0) * ((1.0 - u) * 8.0).min(1.0);
                ((lp_l * 0.7 + hum) * env, (lp_l * 0.65 + hum) * env)
            }
            SynthKind::SubwayRumble => {
                lp_l += 0.018 * (n1 - lp_l);
                let rumble = (TAU * 42.0 * t).sin() * 0.22 + (TAU * 84.0 * t).sin() * 0.1;
                let env = (u * std::f32::consts::PI).sin().powf(0.7);
                ((lp_l * 0.9 + rumble) * env, (lp_l * 0.85 + rumble) * env)
            }
            SynthKind::PlasmaPulse(v) => {
                let freq = (1400.0 + v as f32 * 220.0) * (-t * 7.5).exp() + 140.0;
                phase += TAU * freq / sr;
                let env = (-t * 5.2).exp();
                let s = (phase.sin() * 0.65 + (phase * 2.0).sin() * 0.25).tanh() * env * 0.8;
                (s, s * 0.95)
            }
            SynthKind::HoloOpen(v) => {
                let f = 320.0 + v as f32 * 50.0 + u * 640.0;
                let env = (u * 12.0).min(1.0) * (1.0 - u).powf(0.7);
                let l = ((TAU * f * t).sin() * 0.45 + (TAU * f * 1.5 * t).sin() * 0.25) * env * 0.7;
                let r = ((TAU * (f * 1.01) * t).sin() * 0.45 + (TAU * f * 1.5 * t).sin() * 0.25)
                    * env
                    * 0.7;
                (l, r)
            }
            SynthKind::WarpCharge(v) => {
                let f = 90.0 + (u * u) * (760.0 + v as f32 * 120.0);
                phase += TAU * f / sr;
                let env = u.powf(0.5) * ((1.0 - u) * 14.0).min(1.0);
                let s = (phase.sin() * 0.55 + (phase * 1.5).sin() * 0.25) * env * 0.75;
                (s, s)
            }
            SynthKind::HealShimmer(v) => {
                let f = 587.33 * (1.0 + v as f32 * 0.12);
                let env = (u * 6.0).min(1.0) * (1.0 - u).powf(1.3);
                let mod_ = 0.65 + 0.35 * (TAU * 7.5 * t).sin();
                let l = ((TAU * f * t).sin() * 0.4
                    + (TAU * f * 1.5 * t).sin() * 0.3
                    + (TAU * f * 2.0 * t).sin() * 0.2)
                    * env
                    * mod_
                    * 0.65;
                let r = ((TAU * (f * 1.005) * t).sin() * 0.4
                    + (TAU * f * 1.5 * t).sin() * 0.3
                    + (TAU * f * 2.0 * t).sin() * 0.2)
                    * env
                    * mod_
                    * 0.65;
                (l, r)
            }
            SynthKind::FireballCast(v) => {
                let env = (u * 8.0).min(1.0) * (-t * 2.4).exp();
                lp_l += (0.06 + 0.15 * (1.0 - u)) * (n1 - lp_l);
                lp_r += (0.06 + 0.15 * (1.0 - u)) * (n2 - lp_r);
                let roar = (TAU * (95.0 + v as f32 * 18.0) * t).sin() * 0.25;
                ((lp_l * 0.95 + roar) * env, (lp_r * 0.95 + roar) * env)
            }
            SynthKind::PotionDrink(v) => {
                let gulp = (TAU * (4.5 + v as f32 * 0.6) * t).sin().max(0.0);
                let f = 260.0 + gulp * 340.0;
                phase += TAU * f / sr;
                let env = (1.0 - u).powf(0.5);
                let s = (phase.sin() * 0.55 + n1 * 0.08) * gulp * env * 0.75;
                (s, s * 0.95)
            }
        };

        out.push(l.clamp(-1.0, 1.0));
        if channels == 2 {
            out.push(r.clamp(-1.0, 1.0));
        }
    }

    DecodedAudio {
        samples: out,
        sample_rate,
        channels,
    }
}
