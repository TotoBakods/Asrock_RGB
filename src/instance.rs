//! Keeps the app to one copy: starting it again opens the window of the running one.

use std::{ptr::null_mut, thread};

use winapi::um::{
    errhandlingapi::GetLastError,
    synchapi::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject},
    winbase::{INFINITE, WAIT_OBJECT_0},
    winuser::{ASFW_ANY, AllowSetForegroundWindow, FindWindowW, SetForegroundWindow},
};

const ERROR_ALREADY_EXISTS: u32 = 183;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Returns false when another copy is running, after asking it to open its window.
pub fn claim(on_open: impl Fn() + Send + 'static) -> bool {
    // installer.iss (AppMutex) looks for this name to know the app is open. Windows frees it on exit.
    let mutex = wide("ASRockRgbRunning");
    let event = wide("ASRockRgbOpen");
    // SAFETY: both names are null-terminated and outlive the calls; the event is never closed.
    unsafe {
        CreateMutexW(null_mut(), 0, mutex.as_ptr());
        let running = GetLastError() == ERROR_ALREADY_EXISTS;
        let event = CreateEventW(null_mut(), 0, 0, event.as_ptr());
        if running {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event);
            return false;
        }
        let event = event as usize; // handles are plain numbers, but raw pointers cannot cross threads
        thread::spawn(move || {
            while WaitForSingleObject(event as _, INFINITE) == WAIT_OBJECT_0 {
                on_open();
            }
        });
    }
    true
}

pub fn bring_to_front(title: &str) {
    let title = wide(title);
    // SAFETY: the title is null-terminated; a missing window gives null, which Windows ignores.
    unsafe { SetForegroundWindow(FindWindowW(null_mut(), title.as_ptr())) };
}
