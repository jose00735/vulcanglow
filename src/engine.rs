//! Drives the keyboard from the saved settings. Only one instance does so at a time; the others
//! just edit the settings and the running one picks them up.
use crate::config::{dir, Config};
use crate::device::{Keyboard, Result};
use crate::effects::{render, XBOX_SECONDS};
use crate::layout::LEDS;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{fs, thread::sleep};

pub static STOP: AtomicBool = AtomicBool::new(false);
pub static STATUS: Mutex<String> = Mutex::new(String::new());

const TICK: Duration = Duration::from_millis(33);

fn status(s: impl Into<String>) {
    let s = s.into();
    let mut now = STATUS.lock().unwrap();
    if *now != s {
        eprintln!("{s}");
        *now = s;
    }
}

/// Runs until STOP is set, reconnecting whenever the keyboard is unplugged.
pub fn run() -> Result<()> {
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let lock = fs::File::create(dir().join("lock")).map_err(|e| e.to_string())?;
    while lock.try_lock().is_err() {
        status("Another vulcanglow is driving the keyboard; changes are sent to it.");
        if STOP.load(Relaxed) {
            return Ok(());
        }
        sleep(Duration::from_millis(300));
    }
    while !STOP.load(Relaxed) {
        if let Err(e) = Keyboard::open().and_then(drive) {
            status(e);
            for _ in 0..20 {
                if !STOP.load(Relaxed) {
                    sleep(Duration::from_millis(100));
                }
            }
        }
    }
    Ok(())
}

fn drive(mut kb: Keyboard) -> Result<()> {
    kb.take_over()?;
    status("Connected to the Vulcan II Mini.");
    let start = Instant::now();
    let (mut config, mut tick) = (Config::load(), 0u32);
    let mut last = None;
    while !STOP.load(Relaxed) {
        let began = Instant::now();
        if tick % 6 == 0 {
            config = Config::load();
        }
        let frame = config.frame(start.elapsed().as_secs_f32());
        // Still pictures are only repeated now and then.
        if last != Some(frame) || tick % 60 == 0 {
            kb.show(&frame)?;
            last = Some(frame);
        }
        tick = tick.wrapping_add(1);
        sleep(TICK.saturating_sub(began.elapsed()));
    }
    kb.release()
}

/// Plays the Xbox show once, then gives the lights back.
pub fn xbox_show() -> Result<()> {
    // Count from now, so time spent opening the keyboard doesn't delay the show.
    let start = Instant::now();
    let mut kb = Keyboard::open()?;
    kb.take_over()?;
    let mut shown = Ok(());
    while start.elapsed().as_secs_f32() < XBOX_SECONDS && !STOP.load(Relaxed) && shown.is_ok() {
        let began = Instant::now();
        shown = kb.show(&render("xbox", start.elapsed().as_secs_f32(), [0; 3], &[[0; 3]; LEDS]));
        sleep(TICK.saturating_sub(began.elapsed()));
    }
    kb.release()?;
    shown
}
