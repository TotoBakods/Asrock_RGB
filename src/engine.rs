//! Background thread that owns the controller, so waiting for the board never freezes the window.
//! It only sends something when a setting changes: on real fans, any color write can flash white.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use crate::controller::{Controller, Result, Zone};

/// Seen on real fans: 12 changes a second are mostly smooth, 25 always flicker.
const CHANGE_GAP: Duration = Duration::from_millis(85);
/// Waiting for a pause in the changes spares the board's permanent memory.
const SAVE_DELAY: Duration = Duration::from_millis(1500);
/// Opening a frozen controller takes about a minute. Quitting does not wait for that.
const QUIT_WAIT: Duration = Duration::from_secs(3);

enum Command {
    Load,
    Set(Vec<Zone>),
    Quit,
}

pub enum Report {
    Loaded(Vec<Zone>),
    Saved,
    Failed(String),
}

pub struct Engine {
    commands: Sender<Command>,
    /// Disconnects when the thread ends.
    running: Receiver<()>,
}

impl Engine {
    pub fn start(report: impl Fn(Report) + Send + 'static) -> Self {
        let (commands, inbox) = channel();
        let (alive, running) = channel();
        thread::spawn(move || {
            let _alive: Sender<()> = alive;
            run(&inbox, report);
        });
        Self { commands, running }
    }

    pub fn load(&self) {
        let _ = self.commands.send(Command::Load); // only fails once the thread is gone
    }

    pub fn set(&self, zones: Vec<Zone>) {
        let _ = self.commands.send(Command::Set(zones));
    }

    /// Waits until the last changes are saved.
    pub fn quit(self) {
        let _ = self.commands.send(Command::Quit);
        let _ = self.running.recv_timeout(QUIT_WAIT);
    }
}

#[derive(Default)]
struct Session {
    /// Opened again on the next change after an error.
    controller: Option<Controller>,
    wanted: Vec<Zone>,
    /// Set while there are changes that are not saved yet.
    save_at: Option<Instant>,
    board_changed: bool,
}

impl Session {
    fn load(&mut self) -> Result<Vec<Zone>> {
        let controller = Controller::open()?;
        let zones = controller.read_zones()?;
        self.controller = Some(controller);
        self.wanted.clone_from(&zones);
        Ok(zones)
    }

    /// Applies new settings and saves them once they are due. Returns whether it saved.
    fn step(&mut self, set: Option<Vec<Zone>>, quit: bool) -> Result<bool> {
        if let Some(zones) = set {
            self.wanted = zones;
            self.save_at = Some(Instant::now() + SAVE_DELAY);
        }
        let Some(save_at) = self.save_at else { return Ok(false) };
        let controller = match &self.controller {
            Some(controller) => controller,
            None => self.controller.insert(Controller::open()?),
        };
        for zone in &self.wanted {
            self.board_changed |= controller.write_zone(zone)?; // only writes what differs
        }
        if !quit && Instant::now() < save_at {
            return Ok(false);
        }
        if self.board_changed {
            controller.save()?;
        }
        (self.save_at, self.board_changed) = (None, false);
        Ok(true)
    }
}

fn run(inbox: &Receiver<Command>, report: impl Fn(Report)) {
    let mut session = Session::default();
    let mut failing = false;
    loop {
        let first = match session.save_at {
            Some(at) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let first = match first {
            Ok(command) => Some(command),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Command::Quit),
        };

        // Dragging a slider sends many changes; only the newest matters.
        let (mut load, mut set, mut quit) = (false, None, false);
        for command in first.into_iter().chain(inbox.try_iter()) {
            match command {
                Command::Load => load = true,
                Command::Set(zones) => set = Some(zones),
                Command::Quit => quit = true,
            }
        }

        let result = if load {
            session.load().map(|zones| {
                report(Report::Loaded(zones));
                false
            })
        } else {
            session.step(set, quit)
        };
        match result {
            Ok(saved) => {
                if saved {
                    report(Report::Saved);
                }
                failing = false;
            }
            Err(error) => {
                session.controller = None;
                session.save_at = session.save_at.map(|_| Instant::now() + SAVE_DELAY); // tries again then
                if !failing {
                    report(Report::Failed(error.to_string()));
                }
                failing = !load;
            }
        }
        if quit {
            return;
        }
        thread::sleep(CHANGE_GAP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Changes the lights for a moment, then restores them. Run: cargo test -- --ignored
    #[test]
    #[ignore = "needs an ASRock Polychrome USB board"]
    fn changes_reach_the_board_at_once_and_are_saved_later() {
        let mut session = Session::default();
        assert!(!session.step(None, false).unwrap() && session.controller.is_none());
        let before = session.load().unwrap();
        let mut wanted = before.clone();
        wanted[0] = Zone { effect: 1, rgb: [1, 2, 3], ..wanted[0] };

        let saved_at_once = session.step(Some(wanted.clone()), false).unwrap();
        session.controller = None; // as after an error
        let saved_too_early = session.step(None, false).unwrap();
        let during = session.controller.as_ref().unwrap().read_zones().unwrap();
        session.step(Some(before.clone()), false).unwrap();
        let saved_on_quit = session.step(None, true).unwrap();

        assert!(!saved_at_once && !saved_too_early && saved_on_quit);
        assert_eq!((during, session.load().unwrap()), (wanted, before));
        assert!(session.save_at.is_none());
    }
}
