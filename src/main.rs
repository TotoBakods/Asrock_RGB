#![windows_subsystem = "windows"]

mod controller;
mod engine;
mod instance;
mod settings;

use std::{cell::RefCell, rc::Rc, time::Duration};

use controller::{EFFECTS, HEADERS, NO_ANSWER, Zone};
use engine::{Engine, Report};
use slint::{Color, ModelRc, SharedString, VecModel};

slint::include_modules!();

const TITLE: &str = "ASRock RGB"; // matches the title in app.slint

thread_local! {
    /// Lets the engine and a second copy of the app reach the UI, which lives on this thread.
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

fn with_app(action: impl FnOnce(&App)) {
    if let Some(app) = APP.with_borrow(Clone::clone) {
        action(&app);
    }
}

struct App {
    window: AppWindow,
    engine: Engine,
    zones: RefCell<Vec<Zone>>,
}

impl App {
    fn selected(&self) -> usize {
        self.window.get_selected() as usize
    }

    fn open(&self) {
        if let Err(error) = self.window.show() {
            self.status(&error.to_string(), true);
        }
        self.window.window().set_minimized(false);
        instance::bring_to_front(TITLE);
    }

    fn status(&self, message: &str, failed: bool) {
        self.window.set_status(message.into());
        self.window.set_failed(failed);
    }

    fn report(&self, report: Report) {
        match report {
            Report::Loaded(zones) => {
                // Fans and strips are usually on a header with many LEDs.
                let first = zones.iter().rposition(|zone| zone.leds > 1);
                self.zones.replace(zones);
                self.window.set_selected(first.unwrap_or(0) as i32);
                self.status("", false);
                self.show_headers();
                self.show_color();
            }
            Report::Saved => self.status("Saved", false),
            Report::Failed(error) => self.status(&error, true),
        }
    }

    fn show_headers(&self) {
        let headers: Vec<Header> = self.zones.borrow().iter().map(header).collect();
        self.window.set_headers(ModelRc::new(VecModel::from(headers)));
    }

    /// Moves the color controls to the selected header's color.
    fn show_color(&self) {
        if let Some(zone) = self.zones.borrow().get(self.selected()) {
            self.window.set_hex(hex(zone.rgb).into());
            self.window.invoke_show_color(color(zone.rgb));
        }
    }

    fn edit(&self, change: impl FnOnce(&mut Zone)) {
        if let Some(zone) = self.zones.borrow_mut().get_mut(self.selected()) {
            change(zone);
        }
        self.show_headers();
        self.status("Saving...", false);
        self.engine.set(self.zones.borrow().clone());
    }
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb_u8(r, g, b)
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn header(zone: &Zone) -> Header {
    let built_in = EFFECTS.iter().position(|(id, _)| *id == zone.effect);
    Header {
        name: HEADERS[zone.index as usize].into(),
        effect: built_in.map_or(-1, |index| index as i32),
        effect_name: built_in.map_or("Set by another app", |index| EFFECTS[index].1).into(),
        color: color(zone.rgb),
        speed: f32::from(255 - zone.speed) / 255.0,
        uses_color: zone.uses_color(),
        uses_speed: zone.uses_speed(),
    }
}

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

fn connect(window: &AppWindow) {
    window.on_select(|index| {
        with_app(|app| {
            app.window.set_selected(index);
            app.show_color();
        });
    });
    window.on_pick_effect(|index| with_app(|app| app.edit(|zone| zone.effect = EFFECTS[index as usize].0)));
    window.on_pick_color(|color| {
        with_app(|app| {
            let rgb = [color.red(), color.green(), color.blue()];
            app.edit(|zone| zone.rgb = rgb);
            app.window.set_hex(hex(rgb).into());
        });
    });
    window.on_type_hex(|text| {
        with_app(|app| {
            if let Some(rgb) = parse_hex(&text) {
                app.edit(|zone| zone.rgb = rgb);
                app.window.invoke_show_color(color(rgb));
            }
        });
    });
    window.on_pick_speed(|value| with_app(|app| app.edit(|zone| zone.speed = 255 - (value * 255.0).round() as u8)));
    window.on_retry(|| with_app(|app| app.engine.load()));
    window.on_pick_startup(|enabled| {
        with_app(|app| {
            if let Err(error) = settings::start_with_windows(enabled) {
                app.status(&format!("Could not change the startup setting: {error}"), true);
            }
            app.window.set_startup(settings::starts_with_windows());
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let open = || {
        let _ = slint::invoke_from_event_loop(|| with_app(App::open)); // only fails while quitting
    };
    if !instance::claim(open) {
        return Ok(());
    }

    let window = AppWindow::new()?;
    window.set_board(controller::board_name().into());
    window.set_effects(ModelRc::new(VecModel::from(EFFECTS.map(|(_, name)| SharedString::from(name)).to_vec())));
    window.set_startup(settings::starts_with_windows());
    connect(&window);

    let tray = Tray::new()?;
    tray.on_open(|| with_app(App::open));
    tray.on_quit(|| {
        let _ = slint::quit_event_loop(); // only fails when already quitting
    });

    let engine = Engine::start(|report| {
        let _ = slint::invoke_from_event_loop(move || with_app(|app| app.report(report)));
    });
    engine.load();
    let app = App {
        window,
        engine,
        zones: RefCell::default(),
    };
    APP.set(Some(Rc::new(app)));
    if !std::env::args().any(|argument| argument == "--background") {
        with_app(App::open);
    }

    // A frozen controller keeps the engine waiting for about a minute before it reports an error.
    slint::Timer::single_shot(Duration::from_secs(6), || {
        with_app(|app| {
            if app.zones.borrow().is_empty() {
                app.status(NO_ANSWER, true);
            }
        });
    });

    let result = slint::run_event_loop_until_quit();
    if let Some(app) = APP.take().and_then(Rc::into_inner) {
        app.engine.quit();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::parse_hex;

    #[test]
    fn color_codes_need_exactly_six_hex_digits() {
        assert_eq!(parse_hex("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_hex(" 0A0b0c "), Some([10, 11, 12]));
        for bad in ["", "#fff", "#ff80000", "+f8000", "#gg0000", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
