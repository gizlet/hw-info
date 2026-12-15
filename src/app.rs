//! What the controls do, page by page.

use crate::input::{Button, Controls};
use crate::report::{self, Report};
use crate::text::Lang;
use std::cell::Cell;

pub const TABS: usize = 5;
pub const CONTROLS_TAB: usize = 3;
/// Seconds START is held to leave the button test.
pub const EXIT_HOLD: f32 = 1.5;

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub until: f64,
}

pub struct App {
    pub lang: Lang,
    pub tab: usize,
    pub scroll: [f32; TABS],
    /// How far the current page can scroll, set while drawing it.
    pub max_scroll: Cell<f32>,
    pub testing: bool,
    pub exit_hold: f32,
    pub report: Report,
    pub uptime_s: Option<u64>,
    pub load: String,
    pub toast: Option<Toast>,
    pub can_rumble: Option<bool>,
    pub now: f64,
    pub since: f64,
    pub quit: bool,
}

impl App {
    pub fn new(report: Report, now: f64) -> App {
        App {
            lang: Lang::detect(),
            tab: 0,
            scroll: [0.0; TABS],
            max_scroll: Cell::new(0.0),
            testing: false,
            exit_hold: 0.0,
            report,
            uptime_s: None,
            load: String::new(),
            toast: None,
            can_rumble: None,
            now,
            since: now,
            quit: false,
        }
    }

    fn toast(&mut self, text: String, error: bool) {
        self.toast = Some(Toast { text, error, until: self.now + 4.0 });
    }

    pub fn update(&mut self, c: &mut Controls, now: f64, dt: f32) {
        self.now = now;
        if self.toast.as_ref().is_some_and(|t| t.until < now) {
            self.toast = None;
        }
        if self.testing {
            // Every button is shown, none acts: only holding START leaves.
            if c.down(Button::Start) {
                self.exit_hold += dt;
                if self.exit_hold >= EXIT_HOLD {
                    self.testing = false;
                    self.exit_hold = 0.0;
                }
            } else {
                self.exit_hold = 0.0;
            }
            return;
        }
        if c.pressed(Button::Select) {
            self.lang = self.lang.toggle();
        }
        if c.pressed(Button::L1) {
            self.tab = (self.tab + TABS - 1) % TABS;
            self.since = now;
        }
        if c.pressed(Button::R1) {
            self.tab = (self.tab + 1) % TABS;
            self.since = now;
        }
        let max = self.max_scroll.get();
        let scroll = &mut self.scroll[self.tab];
        if c.nav(Button::Down) {
            *scroll = (*scroll + 120.0).min(max);
        }
        if c.nav(Button::Up) {
            *scroll = (*scroll - 120.0).max(0.0);
        }
        *scroll = scroll.clamp(0.0, max);
        if self.tab == CONTROLS_TAB {
            if self.can_rumble.is_none() {
                self.can_rumble = Some(c.can_rumble());
            }
            if c.pressed(Button::A) {
                self.testing = true;
                self.exit_hold = 0.0;
                return;
            }
            if c.pressed(Button::Y) {
                if self.can_rumble == Some(true) {
                    c.rumble(0.8, 0.6, 500);
                    self.toast(self.lang.pick("震动 0.5 秒", "Rumbling for 0.5 s").into(), false);
                } else {
                    self.toast(self.lang.pick("没有找到震动马达", "No rumble motor found").into(), true);
                }
            }
        }
        if c.pressed(Button::X) {
            match report::export(&self.report) {
                Ok(path) => {
                    let path = report::tilde(&path);
                    let text = match self.lang {
                        Lang::Zh => format!("报告已导出：{path}"),
                        Lang::En => format!("Report saved: {path}"),
                    };
                    self.toast(text, false);
                }
                Err(e) => {
                    let text = match self.lang {
                        Lang::Zh => format!("导出失败：{e}"),
                        Lang::En => format!("Could not save: {e}"),
                    };
                    self.toast(text, true);
                }
            }
        }
        if c.pressed(Button::B) {
            self.quit = true;
        }
    }
}
