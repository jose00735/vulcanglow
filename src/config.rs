//! Settings in a small `key=value` file, shared by the window and `vulcanglow run`.
use crate::device::{Frame, Rgb};
use crate::effects::EFFECTS;
use crate::layout::LEDS;
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, PartialEq)]
pub struct Config {
    pub effect: String,
    pub color: Rgb,
    pub speed: f32,
    pub brightness: f32,
    pub keys: Frame,
}

impl Default for Config {
    fn default() -> Self {
        let green = [20, 255, 10];
        Self { effect: "static".into(), color: green, speed: 1.0, brightness: 1.0, keys: [green; LEDS] }
    }
}

pub fn dir() -> PathBuf {
    let var = |k| env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) { var("APPDATA") } else { var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))) };
    base.unwrap_or_else(env::temp_dir).join("vulcanglow")
}

pub fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

pub fn hex(c: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl Config {
    pub fn load() -> Self {
        fs::read_to_string(dir().join("config")).map(|s| Self::parse(&s)).unwrap_or_default()
    }

    /// Unknown or damaged entries are ignored, so a bad file never stops the program.
    fn parse(text: &str) -> Self {
        let mut c = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = |lo: f32, hi: f32| v.parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| n.clamp(lo, hi));
            match k {
                "effect" if EFFECTS.contains(&v) => c.effect = v.into(),
                "color" => c.color = parse_color(v).unwrap_or(c.color),
                "speed" => c.speed = number(0.1, 4.0).unwrap_or(c.speed),
                "brightness" => c.brightness = number(0.0, 1.0).unwrap_or(c.brightness),
                "keys" => c.keys.iter_mut().zip(v.split(',')).for_each(|(k, v)| *k = parse_color(v).unwrap_or(*k)),
                _ => {}
            }
        }
        c
    }

    fn text(&self) -> String {
        let keys: Vec<_> = self.keys.iter().map(|&k| hex(k)).collect();
        format!(
            "effect={}\ncolor={}\nspeed={}\nbrightness={}\nkeys={}\n",
            self.effect, hex(self.color), self.speed, self.brightness, keys.join(",")
        )
    }

    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(dir())?;
        // Write then rename, so a running instance never reads half a file.
        let tmp = dir().join("config.new");
        fs::write(&tmp, self.text())?;
        fs::rename(tmp, dir().join("config"))
    }

    pub fn frame(&self, t: f32) -> Frame {
        let t = t * self.speed;
        let t = if self.effect == "xbox" { t % (crate::effects::XBOX_SECONDS + 1.0) } else { t };
        crate::effects::render(&self.effect, t, self.color, &self.keys)
            .map(|c| c.map(|v| (v as f32 * self.brightness) as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_bad_input() {
        let mut c = Config { effect: "wave".into(), speed: 2.5, ..Default::default() };
        c.keys[3] = [1, 2, 3];
        assert!(Config::parse(&c.text()) == c);
        assert!(Config::parse("effect=nope\ncolor=zzz\nspeed=NaN\nbrightness=\nkeys=,,é") == Config::default());
    }
}
