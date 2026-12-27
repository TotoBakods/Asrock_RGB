//! ASRock Polychrome USB controller.
//! Protocol reference: OpenRGB, Controllers/ASRockPolychromeUSBController.

use std::error::Error;

use hidapi::{HidApi, HidDevice};
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

const VENDOR: u16 = 0x26CE;
const PRODUCT: u16 = 0x01A2;

const WRITE_ZONE: u8 = 0x10;
const READ_ZONE: u8 = 0x11;
const SAVE: u8 = 0x12;
const READ_CONFIG: u8 = 0x14;
const CONFIG_PRESENT: u8 = 0x01;
const CONFIG_LED_COUNTS: u8 = 0x02;
const CONFIG_RG_SWAP: u8 = 0x03;

pub const NO_ANSWER: &str = "The RGB controller did not answer. If trying again does not help, shut down, switch the power supply off for 30 seconds and start again.";

/// Header names, by the controller's zone number.
pub const HEADERS: [&str; 8] = [
    "RGB header 1",
    "RGB header 2",
    "Addressable header 1",
    "Addressable header 2",
    "Chipset",
    "I/O cover",
    "Board edge",
    "Addressable header 3 / audio",
];

/// Effects the board runs by itself. Never send mode 0x11: it freezes this controller until the
/// power is cut.
pub const EFFECTS: [(u8, &str); 14] = [
    (0, "Off"),
    (1, "Static"),
    (2, "Breathing"),
    (3, "Strobe"),
    (4, "Spectrum Cycle"),
    (5, "Random"),
    (7, "Wave"),
    (8, "Spring"),
    (9, "Stack"),
    (10, "Cram"),
    (11, "Scan"),
    (12, "Neon"),
    (13, "Water"),
    (14, "Rainbow"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub index: u8,
    pub leds: u8,
    pub effect: u8,
    pub rgb: [u8; 3],
    /// Counts down: 255 is slowest, 0 is fastest.
    pub speed: u8,
}

impl Zone {
    pub fn uses_color(&self) -> bool {
        matches!(self.effect, 1..=3)
    }

    pub fn uses_speed(&self) -> bool {
        !matches!(self.effect, 0 | 1 | 12)
    }

    /// The controller blanks a header's color shortly after Off, so Off always counts as white.
    /// That also keeps the lights visible when switching from Off to a color effect.
    fn normalized(self) -> Self {
        let rgb = if self.effect == 0 { [255; 3] } else { self.rgb };
        Self { rgb, ..self }
    }
}

/// Red and green trade places unless the header's swap bit is set. Works in both directions.
fn wire_order([r, g, b]: [u8; 3], swap_bits: u8, zone: u8) -> [u8; 3] {
    if swap_bits >> zone & 1 == 1 { [r, g, b] } else { [g, r, b] }
}

pub struct Controller {
    device: HidDevice,
    swap_bits: u8,
}

impl Controller {
    pub fn open() -> Result<Self> {
        let device = HidApi::new()?
            .open(VENDOR, PRODUCT)
            .map_err(|_| "No ASRock Polychrome USB controller was found on this PC.")?;
        let mut controller = Self { device, swap_bits: 0 };
        controller.swap_bits = controller.read(READ_CONFIG, CONFIG_RG_SWAP)?[0];
        Ok(controller)
    }

    fn ask(&self, request: &[u8]) -> Result<[u8; 64]> {
        let mut report = [0; 65]; // byte 0 is the HID report number
        report[1..=request.len()].copy_from_slice(request);
        let mut reply = [0; 64];
        // Every program with the device open gets every reply. Drop those meant for others.
        while self.device.read_timeout(&mut reply, 0)? > 0 {}
        self.device.write(&report).map_err(|_| NO_ANSWER)?;
        if self.device.read_timeout(&mut reply, 2000)? == 0 {
            return Err(NO_ANSWER.into());
        }
        Ok(reply)
    }

    fn read(&self, command: u8, index: u8) -> Result<[u8; 8]> {
        let reply = self.ask(&[command, 0, index])?;
        if reply[3] != index {
            return Err("Another RGB program is using the controller. Close it and try again.".into());
        }
        Ok(reply[4..12].try_into()?)
    }

    /// The headers this board says it has, with their current settings.
    pub fn read_zones(&self) -> Result<Vec<Zone>> {
        let present = self.read(READ_CONFIG, CONFIG_PRESENT)?[0];
        let leds = self.read(READ_CONFIG, CONFIG_LED_COUNTS)?;
        (0..8)
            .filter(|zone| present >> zone & 1 == 1)
            .map(|zone| self.read_zone(zone, leds[zone as usize]))
            .collect()
    }

    pub fn read_zone(&self, index: u8, leds: u8) -> Result<Zone> {
        let [effect, a, b, c, speed, ..] = self.read(READ_ZONE, index)?;
        let rgb = wire_order([a, b, c], self.swap_bits, index);
        Ok(Zone { index, leds, effect, rgb, speed }.normalized())
    }

    /// Returns whether anything had to change. The board forgets it at power-off unless saved.
    pub fn write_zone(&self, zone: &Zone) -> Result<bool> {
        let zone = zone.normalized();
        if self.read_zone(zone.index, zone.leds)? == zone {
            return Ok(false);
        }
        let [a, b, c] = wire_order(zone.rgb, self.swap_bits, zone.index);
        self.ask(&[WRITE_ZONE, 0, zone.index, zone.effect, a, b, c, zone.speed, 0xFF])?;
        if self.read_zone(zone.index, zone.leds)? != zone {
            return Err(format!("{} did not keep the setting.", HEADERS[zone.index as usize]).into());
        }
        Ok(true)
    }

    /// Stores the current settings in the board's permanent memory. Not for frequent use.
    pub fn save(&self) -> Result<()> {
        self.ask(&[SAVE]).map(drop)
    }
}

pub fn board_name() -> String {
    let read = || -> std::io::Result<String> {
        let bios = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"HARDWARE\DESCRIPTION\System\BIOS")?;
        let maker: String = bios.get_value("BaseBoardManufacturer")?;
        let model: String = bios.get_value("BaseBoardProduct")?;
        Ok(format!("{maker} {model}"))
    };
    read().unwrap_or_else(|_| "Unknown motherboard".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_order_follows_each_headers_swap_bit() {
        assert_eq!(wire_order([1, 2, 3], 0b1100, 3), [1, 2, 3]);
        assert_eq!(wire_order([1, 2, 3], 0b1100, 0), [2, 1, 3]);
        assert_eq!(wire_order(wire_order([1, 2, 3], 0, 0), 0, 0), [1, 2, 3]);
    }

    /// Changes the lights for a moment, then restores them. Run: cargo test -- --ignored
    #[test]
    #[ignore = "needs an ASRock Polychrome USB board"]
    fn board_keeps_every_effect_on_every_header() {
        let controller = Controller::open().unwrap();
        let before = controller.read_zones().unwrap();
        let mut failed = Vec::new();
        for (effect, name) in EFFECTS {
            for zone in &before {
                if let Err(error) = controller.write_zone(&Zone { effect, rgb: [0x12, 0x34, 0x56], speed: 0xE0, ..*zone }) {
                    failed.push(format!("{name}: {error}"));
                }
            }
        }
        for zone in &before {
            controller.write_zone(zone).unwrap();
        }
        assert!(failed.is_empty(), "{failed:?}");
        assert_eq!(controller.read_zones().unwrap(), before);
    }
}
