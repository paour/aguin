use std::path::PathBuf;

use eframe::egui::{self, Key, Modifiers};
use egui_native_look as look;
use serde::{Deserialize, Serialize};

use crate::history_view::{HistorySettings, HistoryView};
use crate::menu::{Command, MenuBar};
use crate::theme;
use crate::threads_view::{Outcome, ThreadsSettings, ThreadsView};
use crate::trail::Trail;

/// The height of the macOS title bar, so that the tabs line up with the traffic lights.
const TITLE_BAR_HEIGHT: f32 = 28.0;
/// Where the Back button starts, after the traffic lights on macOS.
const STEP_BUTTONS_LEFT: f32 = if cfg!(target_os = "macos") { 78.0 } else { 8.0 };
const STEP_BUTTON_WIDTH: f32 = 24.0;
const TAB_LABELS: [&str; 2] = ["Shell history", "Agent threads"];
const DOCS_URL: &str = "https://docs.atuin.sh/";

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
enum Tab {
    #[default]
    History,
    Threads,
}

impl Tab {
    const ALL: [Self; 2] = [Self::History, Self::Threads];

    fn index(self) -> usize {
        Self::ALL.iter().position(|&tab| tab == self).unwrap_or(0)
    }
}

/// Saved by eframe with the window position and egui's own state.
/// `serde(default)` lets a file written by an older version still load.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    tab: Tab,
    history: HistorySettings,
    threads: ThreadsSettings,
}

/// What Back and Forward return to.
struct Place {
    tab: Tab,
    /// `Thread::id` of the open thread.
    thread: Option<i64>,
    history: HistorySettings,
}

pub struct Paths {
    pub history: PathBuf,
    pub threads: PathBuf,
    pub home: Option<String>,
    pub local_host: Option<String>,
}

pub struct App {
    tab: Tab,
    history: HistoryView,
    threads: ThreadsView,
    menu: MenuBar,
    trail: Trail<Place>,
    /// What the menu shows of the app: the subagents check mark, and whether Back and Forward
    /// are enabled. Set again only when the app's state changes.
    in_menu: Option<(bool, bool, bool)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Paths) -> Self {
        theme::install(&cc.egui_ctx);
        let settings: Settings = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
            .unwrap_or_default();
        Self {
            menu: MenuBar::install(&cc.egui_ctx),
            trail: Trail::default(),
            in_menu: None,
            tab: settings.tab,
            history: HistoryView::new(
                cc.egui_ctx.clone(),
                paths.history,
                paths.home.clone(),
                settings.history,
            ),
            threads: ThreadsView::new(
                cc.egui_ctx.clone(),
                paths.threads,
                paths.home,
                paths.local_host,
                settings.threads,
            ),
        }
    }
}

impl App {
    /// Runs a menu command. The menu takes the key equivalents it shows, so the views never
    /// see those keys on macOS and do the same thing here instead.
    fn run(&mut self, ctx: &egui::Context, command: Command) {
        match command {
            Command::ShowHistory => self.show_tab(Tab::History),
            Command::ShowThreads => self.show_tab(Tab::Threads),
            Command::Back => self.step(false),
            Command::Forward => self.step(true),
            Command::ToggleSubagents => self.threads.toggle_subagents(),
            Command::Find => match self.tab {
                Tab::History => self.history.find(),
                Tab::Threads => self.threads.find(),
            },
            Command::SearchAll => match self.tab {
                Tab::History => self.history.find(),
                Tab::Threads => self.threads.search_all(),
            },
            Command::FindNext | Command::FindPrevious => {
                if self.tab == Tab::Threads {
                    self.threads.find_step(command == Command::FindNext);
                }
            }
            // egui-winit reads the clipboard for these and hands egui the matching event.
            Command::Cut => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCut),
            Command::Copy => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCopy),
            Command::Paste => ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
            Command::Undo => press(ctx, Key::Z, Modifiers::COMMAND),
            Command::Redo => press(ctx, Key::Z, Modifiers::COMMAND.plus(Modifiers::SHIFT)),
            Command::SelectAll => press(ctx, Key::A, Modifiers::COMMAND),
            Command::OpenDocs => ctx.open_url(egui::OpenUrl::new_tab(DOCS_URL)),
        }
        ctx.request_repaint();
    }

    fn place(&self) -> Place {
        Place {
            tab: self.tab,
            thread: self.threads.selected(),
            history: self.history.settings(),
        }
    }

    fn show_tab(&mut self, tab: Tab) {
        if tab != self.tab {
            self.trail.leave(self.place());
            self.tab = tab;
        }
    }

    /// Goes to the previous place, or to the next one after that.
    fn step(&mut self, forward: bool) {
        let current = self.place();
        let Some(place) = self.trail.step(forward, current) else {
            return;
        };
        self.tab = place.tab;
        self.history.restore(place.history);
        if let Some(thread) = place.thread
            && self.threads.selected() != Some(thread)
        {
            self.threads.reopen(thread);
        }
    }

    /// The tabs, centred in the bar, and Back and Forward at its left. On macOS the bar is the window's title bar: dragging it
    /// moves the window, a double click zooms it, and the traffic lights keep their room.
    fn title_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        if cfg!(target_os = "macos") {
            let _ = look::TitleBar::new("").show(ui, rect);
        }
        let mut index = self.tab.index();
        let tabs = look::Segmented::new("tabs", &mut index, &TAB_LABELS)
            .tooltips(&["Cmd+1", "Cmd+2"])
            .width(260.0);
        let height = ui.spacing().interact_size.y;
        ui.put(
            egui::Rect::from_center_size(rect.center(), egui::vec2(260.0, height)),
            tabs,
        );
        self.show_tab(Tab::ALL[index.min(Tab::ALL.len() - 1)]);

        let mut left = rect.left() + STEP_BUTTONS_LEFT;
        for (forward, glyph, name, keys) in [
            (false, "‹", "Back", "Cmd+["),
            (true, "›", "Forward", "Cmd+]"),
        ] {
            let button = look::IconButton::new(glyph)
                .font(egui::FontId::proportional(20.0))
                .accessible_label(name)
                .tooltip(format!("{name} ({keys})"));
            let place = egui::Rect::from_min_size(
                egui::pos2(left, rect.center().y - height / 2.0),
                egui::vec2(STEP_BUTTON_WIDTH, height),
            );
            let enabled = self.trail.can_step(forward);
            let clicked = ui
                .add_enabled_ui(enabled, |ui| ui.put(place, button).clicked())
                .inner;
            if clicked {
                self.step(forward);
            }
            left += STEP_BUTTON_WIDTH;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::follow_system(ctx);
        self.history.poll();
        self.threads.poll();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        for command in self.menu.take_commands() {
            self.run(ui.ctx(), command);
        }
        for (key, command) in [
            (Key::Num1, Command::ShowHistory),
            (Key::Num2, Command::ShowThreads),
            (Key::OpenBracket, Command::Back),
            (Key::CloseBracket, Command::Forward),
        ] {
            if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
                self.run(ui.ctx(), command);
            }
        }
        egui::Panel::top("tabs")
            .exact_size(TITLE_BAR_HEIGHT)
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill))
            .show(ui, |ui| self.title_bar(ui));
        // Read before the views run, because they have already moved on when they report a jump.
        let place = self.place();
        match self.tab {
            Tab::History => {
                if self.history.ui(ui) {
                    self.trail.leave(place);
                }
            }
            Tab::Threads => match self.threads.ui(ui) {
                Some(Outcome::Jumped) => self.trail.leave(place),
                Some(Outcome::ShowHistory { millis, cwd }) => {
                    self.trail.leave(place);
                    self.tab = Tab::History;
                    self.history.show_moment(millis, cwd.as_deref());
                    ui.ctx().request_repaint();
                }
                None => {}
            },
        }
        let (subagents, back, forward) = (
            self.threads.subagents_shown(),
            self.trail.can_step(false),
            self.trail.can_step(true),
        );
        if self.in_menu != Some((subagents, back, forward)) {
            self.menu.set_subagents(subagents);
            self.menu.set_steps(back, forward);
            self.in_menu = Some((subagents, back, forward));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let settings = Settings {
            tab: self.tab,
            history: self.history.settings(),
            threads: self.threads.settings(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }
}

/// Gives egui the key press that the menu took, for the text field that has the focus.
fn press(ctx: &egui::Context, key: Key, modifiers: Modifiers) {
    ctx.input_mut(|input| {
        input.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_settings_fill_in_defaults() {
        let settings: Settings =
            serde_json::from_str(r#"{"tab": "Threads", "history": {"filter": {"query": "git"}}}"#)
                .unwrap();
        assert_eq!(settings.tab, Tab::Threads);
        assert_eq!(settings.history.filter.query, "git");
        assert_eq!(
            settings.history.filter.exit,
            crate::history_filter::ExitFilter::All
        );
        assert_eq!(settings.history.selected, None);
        assert!(!settings.threads.show_subagents);
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let mut settings = Settings::default();
        settings.history.filter.host = Some("mac".into());
        settings.threads.selected = Some("aaaa-1111".into());
        let back: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(back.history.filter.host.as_deref(), Some("mac"));
        assert_eq!(back.threads.selected.as_deref(), Some("aaaa-1111"));
    }
}
