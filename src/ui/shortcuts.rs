//! Global keyboard shortcut dispatch table.
//!
//! Every app-wide shortcut is one row in [`BINDINGS`]. `poll` turns this
//! frame's key presses into [`Action`]s and `SFXCraftApp::run_shortcut`
//! executes them, so adding a shortcut means adding a row and a match arm.

use super::tabs_bar::TabAction;
use super::{RowAction, SFXCraftApp};
use egui::{Id, Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    FocusSearch,
    ToggleAlwaysOnTop,
    NewTab,
    CloseTab,
    ReloadTab,
    NextTab,
    PrevTab,
    /// Zero-based tab index.
    GotoTab(usize),
    Row(RowAction),
    PlayPause,
    StepSelection(i32),
    ToggleStarSelected,
    ToggleLoop,
    ToggleReverse,
    MidiNote(u8),
}

/// Where a binding fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// Always; the key press is consumed so focused widgets don't see it.
    Global,
    /// Only while no text field wants the keyboard.
    NotTyping,
}

/// `cmd` is Ctrl on Windows/Linux and Cmd on macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Mods {
    pub cmd: bool,
    pub shift: bool,
}

const NONE: Mods = Mods {
    cmd: false,
    shift: false,
};
const CMD: Mods = Mods {
    cmd: true,
    shift: false,
};
const CMD_SHIFT: Mods = Mods {
    cmd: true,
    shift: true,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Binding {
    pub mods: Mods,
    pub key: Key,
    pub scope: Scope,
    pub action: Action,
}

const fn bind(mods: Mods, key: Key, scope: Scope, action: Action) -> Binding {
    Binding {
        mods,
        key,
        scope,
        action,
    }
}

use Action as A;
use Scope::{Global as G, NotTyping as N};

pub(super) const BINDINGS: &[Binding] = &[
    // Search and window.
    bind(CMD, Key::F, G, A::FocusSearch),
    bind(CMD_SHIFT, Key::T, G, A::ToggleAlwaysOnTop),
    // Tabs.
    bind(CMD, Key::T, G, A::NewTab),
    bind(CMD, Key::W, G, A::CloseTab),
    bind(NONE, Key::F5, G, A::ReloadTab),
    bind(CMD_SHIFT, Key::Tab, G, A::PrevTab),
    bind(CMD, Key::Tab, G, A::NextTab),
    bind(CMD, Key::Num1, G, A::GotoTab(0)),
    bind(CMD, Key::Num2, G, A::GotoTab(1)),
    bind(CMD, Key::Num3, G, A::GotoTab(2)),
    bind(CMD, Key::Num4, G, A::GotoTab(3)),
    bind(CMD, Key::Num5, G, A::GotoTab(4)),
    bind(CMD, Key::Num6, G, A::GotoTab(5)),
    bind(CMD, Key::Num7, G, A::GotoTab(6)),
    bind(CMD, Key::Num8, G, A::GotoTab(7)),
    bind(CMD, Key::Num9, G, A::GotoTab(8)),
    // File list rows.
    bind(CMD_SHIFT, Key::R, N, A::Row(RowAction::Reveal)),
    bind(CMD_SHIFT, Key::F, N, A::Row(RowAction::BrowseFolder)),
    bind(CMD, Key::E, N, A::Row(RowAction::Rename)),
    bind(CMD, Key::L, N, A::Row(RowAction::Shuffle)),
    bind(NONE, Key::Backspace, N, A::Row(RowAction::Remove)),
    bind(NONE, Key::F, N, A::Row(RowAction::ToggleStar)),
    // Playback and selection.
    bind(NONE, Key::Space, N, A::PlayPause),
    bind(NONE, Key::ArrowDown, N, A::StepSelection(1)),
    bind(NONE, Key::ArrowUp, N, A::StepSelection(-1)),
    bind(NONE, Key::S, N, A::ToggleStarSelected),
    bind(NONE, Key::L, N, A::ToggleLoop),
    bind(NONE, Key::R, N, A::ToggleReverse),
    // Keyboard notes: G3 C4 E4 G4 C5.
    bind(NONE, Key::Num1, N, A::MidiNote(55)),
    bind(NONE, Key::Num2, N, A::MidiNote(60)),
    bind(NONE, Key::Num3, N, A::MidiNote(64)),
    bind(NONE, Key::Num4, N, A::MidiNote(67)),
    bind(NONE, Key::Num5, N, A::MidiNote(72)),
];

fn egui_mods(m: Mods) -> Modifiers {
    let base = if m.cmd {
        Modifiers::COMMAND
    } else {
        Modifiers::NONE
    };
    if m.shift {
        base | Modifiers::SHIFT
    } else {
        base
    }
}

/// Actions triggered this frame, in table order.
pub(super) fn poll(ctx: &egui::Context, typing: bool) -> Vec<Action> {
    let mut out = Vec::new();
    ctx.input_mut(|i| {
        for b in BINDINGS {
            if b.scope == Scope::NotTyping && typing {
                continue;
            }
            let held = i.modifiers;
            // Exact modifier match so Ctrl+Shift+R never also fires Ctrl+R or R.
            if held.command != b.mods.cmd || held.shift != b.mods.shift || held.alt {
                continue;
            }
            let fired = match b.scope {
                Scope::Global => i.consume_key(egui_mods(b.mods), b.key),
                Scope::NotTyping => i.key_pressed(b.key),
            };
            if fired {
                out.push(b.action);
            }
        }
    });
    out
}

/// egui 0.29 reads every Tab key event as "move widget focus", Ctrl and
/// Shift+Ctrl included, before app code runs, so a consumed Ctrl+Tab still
/// walks focus through menus and buttons. Global Tab chords are therefore
/// lifted out of the raw input here and returned as actions instead.
pub(super) fn extract_tab_chords(events: &mut Vec<egui::Event>) -> Vec<Action> {
    let mut out = Vec::new();
    events.retain(|ev| {
        let egui::Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } = ev
        else {
            return true;
        };
        let hit = BINDINGS.iter().find(|b| {
            b.scope == Scope::Global
                && b.key == Key::Tab
                && b.mods.cmd == modifiers.command
                && b.mods.shift == modifiers.shift
                && !modifiers.alt
        });
        match hit {
            Some(b) => {
                out.push(b.action);
                false
            }
            None => true,
        }
    });
    out
}

impl SFXCraftApp {
    /// Call from `eframe::App::raw_input_hook`.
    pub fn intercept_raw_input(&mut self, raw: &mut egui::RawInput) {
        let actions = extract_tab_chords(&mut raw.events);
        self.queued_shortcuts.extend(actions);
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context, now: f64) {
        let typing = ctx.wants_keyboard_input();
        let mut actions = std::mem::take(&mut self.queued_shortcuts);
        actions.extend(poll(ctx, typing));
        for action in actions {
            self.run_shortcut(ctx, action, now);
        }
    }

    fn run_shortcut(&mut self, ctx: &egui::Context, action: Action, now: f64) {
        let n = self.tabs.len();
        let active = self.active_tab.min(n - 1);
        match action {
            Action::FocusSearch => ctx.memory_mut(|m| m.request_focus(Id::new("search_edit"))),
            Action::ToggleAlwaysOnTop => self.toggle_always_on_top(ctx),
            Action::NewTab => self.apply_tab_action(TabAction::AddRight(n - 1), now),
            Action::CloseTab => self.apply_tab_action(TabAction::Close(active), now),
            Action::ReloadTab => self.apply_tab_action(TabAction::Reload, now),
            Action::NextTab => self.active_tab = (active + 1) % n,
            Action::PrevTab => self.active_tab = (active + n - 1) % n,
            Action::GotoTab(k) => {
                if k < n {
                    self.active_tab = k;
                }
            }
            Action::Row(act) => {
                // Shuffle works on the whole list; the rest need a selected row.
                let target = if act == RowAction::Shuffle {
                    Some(String::new())
                } else {
                    self.selected_sound_id.clone()
                };
                if let Some(id) = target {
                    self.apply_row_action(&id, act, now);
                }
            }
            Action::PlayPause => self.toggle_play_pause(),
            Action::StepSelection(d) => self.step_selection(d),
            Action::ToggleStarSelected => {
                if let Some(id) = self.selected_sound_id.clone() {
                    if !self.starred_ids.remove(&id) {
                        self.starred_ids.insert(id);
                    }
                    self.save_state();
                }
            }
            Action::ToggleLoop => self.settings.loop_playback = !self.settings.loop_playback,
            Action::ToggleReverse => self.reverse_playback = !self.reverse_playback,
            Action::MidiNote(note) => self.trigger_midi_note(note, 110),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_are_unique_per_chord() {
        for (i, a) in BINDINGS.iter().enumerate() {
            for b in &BINDINGS[i + 1..] {
                assert!(
                    !(a.mods == b.mods && a.key == b.key),
                    "duplicate chord {:?}+{:?} for {:?} and {:?}",
                    a.mods,
                    a.key,
                    a.action,
                    b.action
                );
            }
        }
    }

    #[test]
    fn ctrl_tab_is_lifted_out_of_raw_events() {
        let key = |shift: bool, ctrl: bool| egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl,
                command: ctrl,
                shift,
                ..Default::default()
            },
        };
        let mut events = vec![key(false, true), key(true, true), key(false, false)];
        let actions = extract_tab_chords(&mut events);
        assert_eq!(actions, vec![Action::NextTab, Action::PrevTab]);
        assert_eq!(events.len(), 1, "plain Tab must stay for widget focus");
    }

    #[test]
    fn goto_tab_bindings_cover_one_to_nine() {
        let mut idx: Vec<usize> = BINDINGS
            .iter()
            .filter_map(|b| match b.action {
                Action::GotoTab(k) => Some(k),
                _ => None,
            })
            .collect();
        idx.sort_unstable();
        assert_eq!(idx, (0..9).collect::<Vec<_>>());
    }

    #[test]
    fn global_bindings_all_use_a_modifier_or_function_key() {
        // A bare letter must never be global: it would swallow typing.
        for b in BINDINGS.iter().filter(|b| b.scope == Scope::Global) {
            assert!(
                b.mods != NONE || matches!(b.key, Key::F5),
                "bare global key {:?}",
                b.key
            );
        }
    }
}
