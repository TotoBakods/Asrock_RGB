//! Starting with Windows. Everything else is stored on the board itself.

use std::io;

use winreg::{RegKey, enums::HKEY_CURRENT_USER};

// installer.iss removes this value on uninstall.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "ASRock RGB";

pub fn starts_with_windows() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .is_ok_and(|key| key.get_value::<String, _>(RUN_NAME).is_ok())
}

pub fn start_with_windows(enabled: bool) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if enabled {
        key.set_value(RUN_NAME, &format!("\"{}\" --background", std::env::current_exe()?.display()))
    } else {
        key.delete_value(RUN_NAME)
    }
}
