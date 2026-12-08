//! Tabs strip per tabsUI.py:35-1012 (SURFACE_INVENTORY.md, "tabs bar").
//!
//! Cited metrics: TabButton 142x32, MaxTabs 12, strip background
//! rgba(255,255,255,0.04) radius 4, tab opacities 0.08 / 0.12 / 0.16, scroll and
//! side buttons square 32x32,
//! scroll animation 300ms OutQuad, vertical dropdown 180 wide on #282828.
//! The icon art is unrecovered, so glyphs are painter-drawn.

use super::*;
use egui::{Order, Response, UiBuilder};

const SCROLL_SECS: f64 = 0.3; // scroll animation 300ms OutQuad
const SLIDE_SECS: f64 = 0.2; // removal slide 200ms InOutCubic

#[derive(Clone, Copy)]
enum TabAction {
    AddRight(usize),
    Duplicate(usize),
    Reload,
    Close(usize),
    CloseAll,
    OpenGroup(usize),
    SaveGroup,
    ManageGroups,
}

#[derive(Clone, Copy)]
enum Chevron {
    Left,
    Right,
    Down,
}

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Slide a tab to its slot over SLIDE_SECS (InOutCubic), so a removal, insert
/// or reorder moves the neighbours instead of snapping (TabButton.animateMovePos).
fn slide_x(ui: &Ui, tab_id: usize, target: f32, now: f64) -> f32 {
    let id = Id::new(("tab_slide", tab_id));
    let (start, goal, t0): (f32, f32, f64) =
        ui.data(|d| d.get_temp(id))
            .unwrap_or((target, target, f64::NEG_INFINITY));
    let p = ease_in_out_cubic(((now - t0) / SLIDE_SECS).clamp(0.0, 1.0)) as f32;
    let cur = start + (goal - start) * p;
    if (goal - target).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, (cur, target, now)));
        ui.ctx().request_repaint();
        return cur;
    }
    if p < 1.0 {
        ui.ctx().request_repaint();
    }
    cur
}

fn ease_out_quad(t: f64) -> f64 {
    1.0 - (1.0 - t) * (1.0 - t)
}

fn side_button_fill(resp: &Response, t: &UiTokens) -> Color32 {
    if resp.hovered() && !resp.is_pointer_button_down_on() {
        t.tab_hover
    } else {
        t.tab_base
    }
}

fn paint_chevron(ui: &Ui, rect: Rect, kind: Chevron, col: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.5_f32, col);
    let (a, b, d) = match kind {
        Chevron::Left => (
            Pos2::new(c.x + 2.0, c.y - 4.0),
            Pos2::new(c.x - 2.0, c.y),
            Pos2::new(c.x + 2.0, c.y + 4.0),
        ),
        Chevron::Right => (
            Pos2::new(c.x - 2.0, c.y - 4.0),
            Pos2::new(c.x + 2.0, c.y),
            Pos2::new(c.x - 2.0, c.y + 4.0),
        ),
        Chevron::Down => (
            Pos2::new(c.x - 4.0, c.y - 2.0),
            Pos2::new(c.x, c.y + 2.0),
            Pos2::new(c.x + 4.0, c.y - 2.0),
        ),
    };
    ui.painter().line_segment([a, b], stroke);
    ui.painter().line_segment([b, d], stroke);
}

fn paint_plus(ui: &Ui, rect: Rect, col: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.5_f32, col);
    ui.painter().line_segment(
        [Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)],
        stroke,
    );
    ui.painter().line_segment(
        [Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)],
        stroke,
    );
}

fn paint_cross(ui: &Ui, rect: Rect, col: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.5_f32, col);
    ui.painter().line_segment(
        [
            Pos2::new(c.x - 3.5, c.y - 3.5),
            Pos2::new(c.x + 3.5, c.y + 3.5),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            Pos2::new(c.x - 3.5, c.y + 3.5),
            Pos2::new(c.x + 3.5, c.y - 3.5),
        ],
        stroke,
    );
}

fn side_button(ui: &mut Ui, rect: Rect, id: Id, tip: &str, t: &UiTokens) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    ui.painter()
        .rect_filled(rect, Rounding::same(RADIUS), side_button_fill(&resp, t));
    resp.on_hover_text(tip)
}

impl SFXCraftApp {
    /// Window-level tab shortcuts (mainWindow.py:75-103, 325-330): Ctrl+T add,
    /// Ctrl+W close, Ctrl+Tab and Ctrl+Shift+Tab cycle, Ctrl+1..9 choose, F5 reload.
    pub fn handle_tab_shortcuts(&mut self, ctx: &egui::Context, now: f64) {
        use egui::Modifiers;
        let (ctrl, shift) = (Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT);
        let n = self.tabs.len();
        let active = self.active_tab.min(n - 1);
        let prev = ctx.input_mut(|i| i.consume_key(shift, Key::Tab));
        let next = !prev && ctx.input_mut(|i| i.consume_key(ctrl, Key::Tab));
        if prev {
            self.active_tab = (active + n - 1) % n;
        } else if next {
            self.active_tab = (active + 1) % n;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, Key::T)) {
            self.apply_tab_action(TabAction::AddRight(n - 1), now);
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, Key::W)) {
            self.apply_tab_action(TabAction::Close(active), now);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.apply_tab_action(TabAction::Reload, now);
        }
        for (k, key) in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ]
        .into_iter()
        .enumerate()
        {
            if k < n && ctx.input_mut(|i| i.consume_key(ctrl, key)) {
                self.active_tab = k;
            }
        }
    }
    pub fn tab_limit_reached(&self) -> bool {
        self.tabs.len() >= TABS_MAX
    }

    fn insert_tab(&mut self, at: usize, view: ViewKind, title: String, query: String) {
        if self.tab_limit_reached() {
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let at = at.min(self.tabs.len());
        self.tabs.insert(
            at,
            BrowserTab {
                id,
                title,
                view,
                search_query: query,
            },
        );
        self.active_tab = at;
    }

    fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 || idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab > idx || self.active_tab >= self.tabs.len() {
            self.active_tab = self.active_tab.saturating_sub(1);
        }
    }

    fn apply_tab_action(&mut self, action: TabAction, now: f64) {
        match action {
            TabAction::AddRight(i) => {
                self.insert_tab(i + 1, ViewKind::Home, "Home".into(), String::new());
            }
            TabAction::Duplicate(i) => {
                let t = self.tabs[i].clone();
                self.insert_tab(i + 1, t.view, t.title, t.search_query);
            }
            TabAction::Reload => self.rescan_local_folders(now),
            TabAction::Close(i) => self.close_tab(i),
            TabAction::CloseAll => {
                self.tabs.truncate(1);
                self.active_tab = 0;
                self.navigate_current_tab(ViewKind::Home, "Home");
                self.current_tab_mut().search_query.clear();
            }
            TabAction::OpenGroup(g) => self.open_tab_group(g, now),
            TabAction::SaveGroup => {
                let n = self.tab_groups.len() + 1;
                self.save_group_dialog = Some((format!("Tab group {n}"), None));
            }
            TabAction::ManageGroups => self.manage_groups_open = true,
        }
    }

    pub fn saved_tabs(&self) -> Vec<SavedTab> {
        self.tabs
            .iter()
            .map(|t| SavedTab {
                title: t.title.clone(),
                view: t.view.clone(),
                search_query: t.search_query.clone(),
            })
            .collect()
    }

    /// Replace every open tab with `tabs` (capped at the tab limit).
    pub fn replace_tabs(&mut self, tabs: &[SavedTab]) {
        if tabs.is_empty() {
            return;
        }
        self.tabs = tabs
            .iter()
            .take(TABS_MAX)
            .map(|t| {
                let id = self.next_tab_id;
                self.next_tab_id += 1;
                BrowserTab {
                    id,
                    title: t.title.clone(),
                    view: t.view.clone(),
                    search_query: t.search_query.clone(),
                }
            })
            .collect();
        self.active_tab = 0;
    }

    fn open_tab_group(&mut self, idx: usize, now: f64) {
        if let Some(group) = self.tab_groups.get(idx).cloned() {
            self.replace_tabs(&group.tabs);
            self.set_toast(format!("Opened tab group {}", group.name), now);
        }
    }

    /// Per-frame: keep the last-session tab list current so it survives a restart.
    pub fn track_open_tabs(&mut self) {
        if self.restore_prompt || self.screenshot_path.is_some() {
            return;
        }
        let now_tabs = self.saved_tabs();
        if now_tabs != self.last_tabs {
            self.last_tabs = now_tabs;
            self.save_state();
        }
    }

    pub fn render_tab_group_dialogs(&mut self, ctx: &egui::Context, now: f64) {
        let t = self.tokens();
        // Restore-on-startup prompt ("Ask every time").
        if self.restore_prompt {
            let (mut restore, mut skip) = (false, false);
            egui::Window::new("Restore tabs")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "Reopen the {} tabs from your last session?",
                        self.last_tabs.len()
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Restore").color(t.on_accent))
                                    .fill(t.accent)
                                    .rounding(Rounding::same(RADIUS)),
                            )
                            .clicked()
                        {
                            restore = true;
                        }
                        if ui.button("Start fresh").clicked() {
                            skip = true;
                        }
                    });
                });
            if restore {
                let tabs = self.last_tabs.clone();
                self.replace_tabs(&tabs);
                self.restore_prompt = false;
            } else if skip {
                self.restore_prompt = false;
            }
        }

        // Save tab group.
        if let Some((mut name, err)) = self.save_group_dialog.clone() {
            let (mut apply, mut cancel) = (false, false);
            let mut err = err;
            egui::Window::new("Save tab group")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Group name:");
                    let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0));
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
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Save").color(t.on_accent))
                                    .fill(t.accent)
                                    .rounding(Rounding::same(RADIUS)),
                            )
                            .clicked()
                        {
                            apply = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                cancel = true;
            }
            if cancel {
                self.save_group_dialog = None;
            } else if apply {
                let trimmed = name.trim().to_string();
                if trimmed.is_empty() {
                    err = Some("Enter a name".to_string());
                    self.save_group_dialog = Some((name, err));
                } else if self.tab_groups.iter().any(|g| g.name == trimmed) {
                    err = Some("A group with that name already exists".to_string());
                    self.save_group_dialog = Some((name, err));
                } else {
                    let tabs = self.saved_tabs();
                    self.tab_groups.push(TabGroup {
                        name: trimmed.clone(),
                        tabs,
                    });
                    self.save_group_dialog = None;
                    self.save_state();
                    self.set_toast(format!("Saved tab group {trimmed}"), now);
                }
            } else {
                self.save_group_dialog = Some((name, err));
            }
        }

        // Manage tab groups.
        if self.manage_groups_open {
            let mut open = true;
            let mut delete: Option<usize> = None;
            let mut open_idx: Option<usize> = None;
            egui::Window::new("Manage tab groups")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    if self.tab_groups.is_empty() {
                        ui.label(RichText::new("No saved tab groups yet").color(t.text_muted));
                    }
                    egui::Grid::new("tab_groups_grid")
                        .num_columns(3)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            for (i, g) in self.tab_groups.iter().enumerate() {
                                ui.label(
                                    RichText::new(format!("{} ({} tabs)", g.name, g.tabs.len()))
                                        .color(t.text_primary),
                                );
                                if ui.small_button("Open").clicked() {
                                    open_idx = Some(i);
                                }
                                if ui.small_button("Delete").clicked() {
                                    delete = Some(i);
                                }
                                ui.end_row();
                            }
                        });
                });
            if let Some(i) = open_idx {
                self.open_tab_group(i, now);
            }
            if let Some(i) = delete {
                self.tab_groups.remove(i);
                self.save_state();
            }
            if !open {
                self.manage_groups_open = false;
            }
        }
    }

    /// Width the strip wants, so the caller can reserve room for the
    /// right-hand utility buttons first.
    #[allow(clippy::needless_range_loop)]
    pub fn render_tabs_strip(&mut self, ui: &mut Ui, max_w: f32, now: f64) {
        let t = self.tokens();
        let n = self.tabs.len();
        let content_w = n as f32 * TAB_W + n.saturating_sub(1) as f32 * TAB_GAP;
        let add_w = TAB_ICON_BTN;
        let fixed = TAB_ICON_BTN + add_w + 2.0 * TAB_GAP;
        let scroll_extra = 2.0 * (TAB_ICON_BTN + TAB_GAP);
        let strip_max = max_w.min(TABS_STRIP_MAX_W).max(fixed);
        let overflow = content_w + fixed > strip_max;
        let view_w = if overflow {
            (strip_max - fixed - scroll_extra).max(TAB_W)
        } else {
            content_w
        };
        let total_w = view_w + fixed + if overflow { scroll_extra } else { 0.0 };

        let (strip, _) = ui.allocate_exact_size(Vec2::new(total_w, TAB_H), Sense::hover());
        ui.painter()
            .rect_filled(strip, Rounding::same(RADIUS), t.bg_main);

        // Left to right: [scroll left] tabs [scroll right] [dropdown] [add].
        let mut x = strip.left();
        let side =
            |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(w, TAB_H));

        let max_off = (content_w - view_w).max(0.0);
        let scroll_id = Id::new("tabs_scroll_anim");
        let (from, to, t0): (f32, f32, f64) =
            ui.data(|d| d.get_temp(scroll_id))
                .unwrap_or((0.0, 0.0, f64::NEG_INFINITY));
        let progress = ((now - t0) / SCROLL_SECS).clamp(0.0, 1.0);
        let mut offset = (from + (to - from) * ease_out_quad(progress) as f32).clamp(0.0, max_off);
        if progress < 1.0 {
            ui.ctx().request_repaint();
        }
        let mut retarget: Option<f32> = None;

        if overflow {
            let r = side(x, TAB_ICON_BTN);
            if side_button(ui, r, Id::new("tabs_scroll_left"), "Scroll left", &t).clicked() {
                retarget = Some(to - (TAB_W + TAB_GAP));
            }
            paint_chevron(ui, r, Chevron::Left, t.text_primary);
            x += TAB_ICON_BTN + TAB_GAP;
        }

        let view_rect = side(x, view_w);
        let mut action: Option<TabAction> = None;
        let mut select: Option<usize> = None;
        let mut reorder: Option<(usize, usize)> = None;
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let active = self.active_tab;

        // Bring the active tab into view when it changes.
        let last_active_id = Id::new("tabs_last_active");
        let last_active: Option<usize> = ui.data(|d| d.get_temp(last_active_id));
        if last_active != Some(active) && overflow {
            let left = active as f32 * (TAB_W + TAB_GAP);
            let right = left + TAB_W;
            if left < to {
                retarget = Some(left);
            } else if right > to + view_w {
                retarget = Some(right - view_w);
            }
        }
        ui.data_mut(|d| d.insert_temp(last_active_id, active));

        ui.allocate_new_ui(UiBuilder::new().max_rect(view_rect), |ui| {
            ui.set_clip_rect(view_rect.intersect(ui.clip_rect()));
            for i in 0..n {
                let slot_x = i as f32 * (TAB_W + TAB_GAP);
                let rect = Rect::from_min_size(
                    Pos2::new(
                        view_rect.left() + slide_x(ui, self.tabs[i].id, slot_x, now) - offset,
                        view_rect.top(),
                    ),
                    Vec2::new(TAB_W, TAB_H),
                );
                if !rect.intersects(view_rect) {
                    continue;
                }
                let resp = ui.interact(
                    rect,
                    Id::new(("tab_btn", self.tabs[i].id)),
                    Sense::click_and_drag(),
                );
                let is_active = i == active;
                let fill = if is_active {
                    t.tab_active
                } else if resp.hovered() || resp.dragged() {
                    t.tab_hover
                } else {
                    t.tab_base
                };
                ui.painter().rect_filled(rect, Rounding::same(RADIUS), fill);

                let show_close = n > 1 && (resp.hovered() || resp.dragged());
                let close_rect = Rect::from_center_size(
                    Pos2::new(
                        rect.right() - TAB_PAD_X - TAB_CLOSE_BTN / 2.0 + 6.0,
                        rect.center().y,
                    ),
                    Vec2::splat(TAB_CLOSE_BTN),
                );
                let close_hover = show_close
                    && pointer.is_some_and(|p| close_rect.contains(p))
                    && !resp.dragged();
                let pad_r = if show_close {
                    TAB_PAD_X + TAB_CLOSE_BTN
                } else {
                    TAB_PAD_X
                };
                let text_col = if is_active {
                    t.text_bright
                } else {
                    t.text_secondary
                };
                let mut job = egui::text::LayoutJob::simple_singleline(
                    self.tabs[i].title.clone(),
                    FontId::proportional(FONT_H2),
                    text_col,
                );
                job.wrap.max_width = (TAB_W - TAB_PAD_X - pad_r).max(10.0);
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                job.wrap.overflow_character = Some('…');
                let galley = ui.fonts(|f| f.layout_job(job));
                let text_pos = Pos2::new(
                    rect.left() + TAB_PAD_X,
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(text_pos, galley, text_col);
                if show_close {
                    if close_hover {
                        ui.painter()
                            .rect_filled(close_rect, Rounding::same(3.0), t.overlay_hover);
                    }
                    paint_cross(ui, close_rect, t.text_primary);
                }

                let resp = resp.on_hover_text(&self.tabs[i].title);
                if resp.clicked() {
                    if close_hover {
                        action = Some(TabAction::Close(i));
                    } else {
                        select = Some(i);
                    }
                }
                if resp.drag_started() {
                    select = Some(i);
                }
                if resp.dragged() {
                    if let Some(p) = pointer {
                        let slot = ((p.x - view_rect.left() + offset) / (TAB_W + TAB_GAP)).floor();
                        let j = (slot.max(0.0) as usize).min(n - 1);
                        if j != i {
                            reorder = Some((i, j));
                        }
                    }
                }
                let full = n >= TABS_MAX;
                let only_home = n == 1
                    && self.tabs[0].view == ViewKind::Home
                    && self.tabs[0].search_query.is_empty();
                let group_names: Vec<String> =
                    self.tab_groups.iter().map(|g| g.name.clone()).collect();
                resp.context_menu(|ui| {
                    if ui
                        .add_enabled(!full, egui::Button::new("Add tab right"))
                        .clicked()
                    {
                        action = Some(TabAction::AddRight(i));
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(!full, egui::Button::new("Duplicate tab"))
                        .clicked()
                    {
                        action = Some(TabAction::Duplicate(i));
                        ui.close_menu();
                    }
                    if ui
                        .add(egui::Button::new("Reload tab").shortcut_text("F5"))
                        .clicked()
                    {
                        action = Some(TabAction::Reload);
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(n > 1, egui::Button::new("Close tab"))
                        .clicked()
                    {
                        action = Some(TabAction::Close(i));
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Tab groups", |ui| {
                        if group_names.is_empty() {
                            ui.add_enabled(false, egui::Button::new("No saved groups"));
                        }
                        for (gi, name) in group_names.iter().enumerate() {
                            if ui.button(name).clicked() {
                                action = Some(TabAction::OpenGroup(gi));
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("Save tab group...").clicked() {
                        action = Some(TabAction::SaveGroup);
                        ui.close_menu();
                    }
                    if ui.button("Manage tab groups...").clicked() {
                        action = Some(TabAction::ManageGroups);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(!only_home, egui::Button::new("Close all tabs"))
                        .clicked()
                    {
                        action = Some(TabAction::CloseAll);
                        ui.close_menu();
                    }
                });
            }
        });
        x += view_w + TAB_GAP;

        if overflow {
            let r = side(x, TAB_ICON_BTN);
            if side_button(ui, r, Id::new("tabs_scroll_right"), "Scroll right", &t).clicked() {
                retarget = Some(to + (TAB_W + TAB_GAP));
            }
            paint_chevron(ui, r, Chevron::Right, t.text_primary);
            x += TAB_ICON_BTN + TAB_GAP;
        }

        // Vertical dropdown listing every tab.
        let drop_rect = side(x, TAB_ICON_BTN);
        let drop_id = Id::new("tabs_dropdown_open");
        let drop_resp = side_button(ui, drop_rect, Id::new("tabs_dropdown_btn"), "All tabs", &t);
        paint_chevron(ui, drop_rect, Chevron::Down, t.text_primary);
        let mut open: bool = ui.data(|d| d.get_temp(drop_id)).unwrap_or(false);
        if drop_resp.clicked() {
            open = !open;
        }
        if open {
            let area = egui::Area::new(Id::new("tabs_dropdown_area"))
                .order(Order::Foreground)
                .fixed_pos(Pos2::new(
                    drop_rect.left() - (TABS_DROPDOWN_W - TAB_ICON_BTN),
                    drop_rect.bottom() + TAB_GAP,
                ))
                .show(ui.ctx(), |ui| {
                    Frame::none()
                        .fill(t.bg_raised)
                        .stroke(Stroke::new(1.0_f32, t.border))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for i in 0..self.tabs.len() {
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(TABS_DROPDOWN_W, TAB_H),
                                    Sense::click(),
                                );
                                let fill = if i == active {
                                    t.bg_pill_active
                                } else if resp.hovered() {
                                    t.bg_hover
                                } else {
                                    t.bg_raised
                                };
                                ui.painter().rect_filled(r, 0.0, fill);
                                let col = if i == active {
                                    t.text_bright
                                } else {
                                    t.text_primary
                                };
                                let mut job = egui::text::LayoutJob::simple_singleline(
                                    self.tabs[i].title.clone(),
                                    FontId::proportional(FONT_H2),
                                    col,
                                );
                                job.wrap.max_width = TABS_DROPDOWN_W - 2.0 * TAB_PAD_X;
                                job.wrap.max_rows = 1;
                                job.wrap.break_anywhere = true;
                                job.wrap.overflow_character = Some('…');
                                let galley = ui.fonts(|f| f.layout_job(job));
                                ui.painter().galley(
                                    Pos2::new(
                                        r.left() + TAB_PAD_X,
                                        r.center().y - galley.size().y / 2.0,
                                    ),
                                    galley,
                                    col,
                                );
                                if resp.clicked() {
                                    select = Some(i);
                                    open = false;
                                }
                            }
                        });
                });
            if let Some(p) = ui
                .input(|i| i.pointer.any_click().then(|| i.pointer.interact_pos()))
                .flatten()
            {
                if !area.response.rect.contains(p) && !drop_rect.contains(p) {
                    open = false;
                }
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
            }
        }
        ui.data_mut(|d| d.insert_temp(drop_id, open));
        x += TAB_ICON_BTN + TAB_GAP;

        // Add button: 32 wide when empty, 16 otherwise.
        let add_rect = side(x, add_w);
        let add_resp = side_button(
            ui,
            add_rect,
            Id::new("tabs_add_btn"),
            if self.tab_limit_reached() {
                "Maximum number of tabs reached"
            } else {
                "Open new tab"
            },
            &t,
        );
        paint_plus(ui, add_rect, t.text_primary);
        if add_resp.clicked() && !self.tab_limit_reached() {
            self.insert_tab(n, ViewKind::Home, "Home".into(), String::new());
        }

        // Apply deferred changes.
        if let Some((from_i, to_i)) = reorder {
            let tab = self.tabs.remove(from_i);
            self.tabs.insert(to_i, tab);
            self.active_tab = to_i;
        } else if let Some(i) = select {
            self.active_tab = i.min(self.tabs.len() - 1);
        }
        if let Some(a) = action {
            self.apply_tab_action(a, now);
        }
        if let Some(t) = retarget {
            let t = t.clamp(0.0, max_off);
            offset = offset.clamp(0.0, max_off);
            ui.data_mut(|d| d.insert_temp(scroll_id, (offset, t, now)));
            ui.ctx().request_repaint();
        }
    }
}
