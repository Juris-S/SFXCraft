//! Alerts strip: persistent, dismissable rows under the search bar for conditions that
//! need attention (missing library folders, failed exports). Transient confirmations
//! stay as toasts.

use super::{SFXCraftApp, ALERT_CLOSE, ALERT_ROW_H, FONT_H2};
use egui::{Align2, FontId, Frame, Id, Rect, Sense, Stroke, Vec2};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertLevel {
    Info,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub level: AlertLevel,
    /// Dedup / dismissal key, e.g. `missing:<path>`.
    pub key: String,
    pub text: String,
}

pub fn missing_key(folder: &Path) -> String {
    format!("missing:{}", folder.display())
}

/// Horizontal padding inside a row and width of the level marker bar.
const ROW_PAD: f32 = 10.0;
const MARKER_W: f32 = 3.0;

impl SFXCraftApp {
    /// Adds an alert unless one with the same key is showing or was dismissed this session.
    pub fn push_alert(
        &mut self,
        level: AlertLevel,
        key: impl Into<String>,
        text: impl Into<String>,
    ) {
        let key = key.into();
        if self.dismissed_alerts.contains(&key) {
            return;
        }
        let text = text.into();
        if let Some(a) = self.alerts.iter_mut().find(|a| a.key == key) {
            a.level = level;
            a.text = text;
            return;
        }
        self.alerts.push(Alert { level, key, text });
    }

    pub fn render_alerts_strip(&mut self, ctx: &egui::Context) {
        if self.alerts.is_empty() {
            return;
        }
        let t = self.tokens();
        let mut dismiss: Option<usize> = None;
        egui::TopBottomPanel::top("alerts_strip")
            .exact_height(self.alerts.len() as f32 * ALERT_ROW_H)
            .frame(
                Frame::new()
                    .fill(t.bg_main)
                    .stroke(Stroke::new(1.0_f32, t.border)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (i, alert) in self.alerts.iter().enumerate() {
                    let (row, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), ALERT_ROW_H),
                        Sense::hover(),
                    );
                    let (bg, marker, fg) = match alert.level {
                        AlertLevel::Info => (t.alert_info_bg, t.accent, t.text_primary),
                        AlertLevel::Warning => {
                            (t.alert_warning_bg, t.alert_warning_fg, t.alert_warning_fg)
                        }
                    };
                    let p = ui.painter();
                    p.rect_filled(row, 0.0, bg);
                    p.rect_filled(
                        Rect::from_min_size(row.min, Vec2::new(MARKER_W, row.height())),
                        0.0,
                        marker,
                    );

                    // Close target spans the full row height; the drawn cross is 8x8.
                    let close_rect = Rect::from_min_max(
                        egui::pos2(row.right() - ALERT_ROW_H, row.top()),
                        row.max,
                    );
                    let close = ui
                        .interact(
                            close_rect,
                            Id::new(("alert_close", &alert.key)),
                            Sense::click(),
                        )
                        .on_hover_text("Dismiss");
                    if close.hovered() {
                        p.rect_filled(close_rect, 0.0, t.row_hover_bg);
                    }
                    let c = close_rect.center();
                    let h = ALERT_CLOSE * 0.5;
                    let stroke = Stroke::new(
                        1.5_f32,
                        if close.hovered() {
                            t.text_bright
                        } else {
                            t.text_secondary
                        },
                    );
                    p.line_segment([c + Vec2::new(-h, -h), c + Vec2::new(h, h)], stroke);
                    p.line_segment([c + Vec2::new(-h, h), c + Vec2::new(h, -h)], stroke);
                    if close.clicked() {
                        dismiss = Some(i);
                    }

                    // Text, truncated to the space left of the close button.
                    let text_rect = Rect::from_min_max(
                        egui::pos2(row.left() + MARKER_W + ROW_PAD, row.top()),
                        egui::pos2(close_rect.left() - ROW_PAD, row.bottom()),
                    );
                    let galley = ui.painter().layout(
                        alert.text.clone(),
                        FontId::proportional(FONT_H2),
                        fg,
                        f32::INFINITY,
                    );
                    let truncated = galley.size().x > text_rect.width();
                    let shown = if truncated {
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            alert.text.clone(),
                            FontId::proportional(FONT_H2),
                            fg,
                        );
                        job.wrap =
                            egui::text::TextWrapping::truncate_at_width(text_rect.width().max(0.0));
                        ui.fonts(|f| f.layout_job(job))
                    } else {
                        galley
                    };
                    let pos = Align2::LEFT_CENTER
                        .align_size_within_rect(shown.size(), text_rect)
                        .min;
                    ui.painter_at(text_rect).galley(pos, shown, fg);
                    if truncated {
                        row_resp.on_hover_text(&alert.text);
                    }
                }
            });
        if let Some(i) = dismiss {
            let a = self.alerts.remove(i);
            self.dismissed_alerts.insert(a.key);
        }
    }
}
