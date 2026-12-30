//! USB protocol of the ROCCAT Vulcan II Mini (1e7d:2f09).
//! Ported from OpenRGB's RoccatVulcanKeyboardController by Mola19 and contributors
//! (GPL-2.0-or-later).
use crate::layout::{LEDS, SLOT};
use hidapi::{HidApi, HidDevice};
use std::{thread::sleep, time::Duration};

pub type Rgb = [u8; 3];
pub type Frame = [Rgb; LEDS];
pub type Result<T> = std::result::Result<T, String>;

const VID: u16 = 0x1e7d;
const PID: u16 = 0x2f09;
const MODE_LEN: usize = 332;
const STATIC: u8 = 0x01;
const DIRECT: u8 = 0x0b;
const MAX_BRIGHTNESS: u8 = 0x45;

pub struct Keyboard {
    ctrl: HidDevice,
    led: HidDevice,
    /// The lighting that was active before we took over, so it can be put back.
    before: Option<Vec<u8>>,
}

impl Keyboard {
    pub fn open() -> Result<Self> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let find = |iface: i32, page: u16| {
            api.device_list()
                .filter(|d| d.vendor_id() == VID && d.product_id() == PID && d.interface_number() == iface)
                .find(|d| d.usage_page() == page)
                .or_else(|| {
                    api.device_list().find(|d| {
                        cfg!(target_os = "linux")
                            && d.vendor_id() == VID
                            && d.product_id() == PID
                            && d.interface_number() == iface
                    })
                })
        };
        let (Some(c), Some(l)) = (find(1, 0xff01), find(3, 0xff00)) else {
            return Err("No ROCCAT Vulcan II Mini found (USB 1e7d:2f09).".into());
        };
        let open = |d: &hidapi::DeviceInfo| {
            d.open_device(&api).map_err(|e| {
                format!("The keyboard is there but can't be opened: {e}. On Linux, install the package (it adds the permission) and replug the keyboard.")
            })
        };
        Ok(Self { ctrl: open(c)?, led: open(l)?, before: None })
    }

    /// Firmware version (103 means 1.03) and layout byte.
    pub fn info(&self) -> Result<(u8, u8)> {
        let mut b = [0u8; 9];
        b[0] = 0x09;
        self.ctrl.get_feature_report(&mut b).map_err(|e| e.to_string())?;
        Ok((b[2], b[6]))
    }

    /// Take over the lights. Nothing is stored: `release` puts the previous lighting back.
    pub fn take_over(&mut self) -> Result<()> {
        let mut b = vec![0u8; MODE_LEN];
        b[0] = 0x11;
        self.before = match self.ctrl.get_feature_report(&mut b) {
            // Only trust a complete report that isn't left over from an earlier takeover.
            Ok(n) if n >= MODE_LEN && valid_mode(&b) && b[4] != DIRECT => Some(b),
            _ => None,
        };
        self.send_mode(&mode_report(DIRECT, None))?;
        self.set_direct(true)
    }

    pub fn show(&self, frame: &Frame) -> Result<()> {
        for p in color_packets(frame) {
            self.led.write(&p).map_err(|e| e.to_string())?;
        }
        // The keyboard acknowledges each frame; drain that so the queue can't fill up.
        let mut b = [0u8; 65];
        let _ = self.led.read_timeout(&mut b, 20);
        while matches!(self.led.read_timeout(&mut b, 0), Ok(n) if n > 0) {}
        Ok(())
    }

    pub fn release(&mut self) -> Result<()> {
        self.set_direct(false)?;
        let report = self.before.take().unwrap_or_else(|| mode_report(0x02, None));
        self.send_mode(&report)
    }

    /// Store fixed colours in the keyboard itself, so they stay without any program running.
    pub fn save_static(&mut self, frame: &Frame) -> Result<()> {
        self.send_mode(&mode_report(STATIC, Some(frame)))?;
        let mut k = [0u8; 123];
        k[..3].copy_from_slice(&[0x13, 0x7b, 0x1e]);
        for (entry, v) in [(4, 0xa4), (5, 0xa5), (16, 0xb0), (22, 0xb6)] {
            k[3 + 4 * entry] = v;
        }
        for _ in 0..3 {
            self.feature(&k)?;
            sleep(Duration::from_millis(25));
        }
        self.set_direct(false)
    }

    fn set_direct(&self, on: bool) -> Result<()> {
        self.feature(&[0x0e, 0x05, on as u8, 0, 0])?;
        self.wait_ready();
        Ok(())
    }

    fn send_mode(&self, report: &[u8]) -> Result<()> {
        self.feature(report)?;
        self.wait_ready();
        Ok(())
    }

    fn feature(&self, data: &[u8]) -> Result<()> {
        self.ctrl.send_feature_report(data).map_err(|e| e.to_string())
    }

    fn wait_ready(&self) {
        for _ in 0..40 {
            let mut b = [0x04u8, 0, 0, 0];
            if self.ctrl.get_feature_report(&mut b).is_ok() && b[1] == 1 {
                return;
            }
            sleep(Duration::from_millis(25));
        }
    }
}

fn checksum(b: &[u8]) -> [u8; 2] {
    b[..MODE_LEN - 2].iter().fold(0u16, |s, &x| s.wrapping_add(x as u16)).to_le_bytes()
}

fn valid_mode(b: &[u8]) -> bool {
    b[0] == 0x11 && b[MODE_LEN - 2..MODE_LEN] == checksum(b)
}

fn mode_report(mode: u8, colors: Option<&Frame>) -> Vec<u8> {
    let mut b = vec![0u8; MODE_LEN];
    b[..9].copy_from_slice(&[0x11, 0x4c, 0x01, 0x02, mode, 0x06, MAX_BRIGHTNESS, 0xfb, 0x00]);
    if let Some(f) = colors {
        for (led, c) in f.iter().enumerate() {
            let at = 9 + SLOT[led] * 3;
            b[at..at + 3].copy_from_slice(c);
        }
    }
    let sum = checksum(&b);
    b[MODE_LEN - 2..].copy_from_slice(&sum);
    b
}

/// One frame = 6 packets: report id 0, 0xA1, packet number, (length in the first), 60 data bytes.
fn color_packets(frame: &Frame) -> [[u8; 65]; 6] {
    let mut p = [[0u8; 65]; 6];
    for (i, b) in p.iter_mut().enumerate() {
        b[1] = 0xa1;
        b[2] = i as u8 + 1;
    }
    p[0][3..5].copy_from_slice(&345u16.to_le_bytes());
    for (led, c) in frame.iter().enumerate() {
        for (ch, &v) in c.iter().enumerate() {
            let at = SLOT[led] * 3 + ch;
            p[at / 60][at % 60 + 5] = v;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_packets_match_the_protocol() {
        let mut f = [[0u8; 3]; LEDS];
        f[0] = [1, 2, 3]; // slot 0
        f[17] = [4, 5, 6]; // slot 18 -> byte 54
        f[21] = [7, 8, 9]; // slot 23 -> byte 69, second packet
        f[68] = [10, 11, 12]; // slot 76 -> byte 228, fourth packet
        let p = color_packets(&f);
        assert_eq!(p[0][..8], [0, 0xa1, 1, 0x59, 0x01, 1, 2, 3]);
        assert_eq!(p[0][59..62], [4, 5, 6]);
        assert_eq!(p[1][..5], [0, 0xa1, 2, 0, 0]);
        assert_eq!(p[1][14..17], [7, 8, 9]);
        assert_eq!(p[3][53..56], [10, 11, 12]);
    }

    #[test]
    fn mode_reports_are_valid() {
        let b = mode_report(STATIC, Some(&[[255, 128, 1]; LEDS]));
        assert_eq!(b.len(), 332);
        assert_eq!(b[..9], [0x11, 0x4c, 0x01, 0x02, 0x01, 0x06, 0x45, 0xfb, 0]);
        assert_eq!(b[9..12], [255, 128, 1]);
        assert!(valid_mode(&b));
    }
}
