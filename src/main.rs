#![cfg_attr(windows, windows_subsystem = "windows")]
mod config;
mod device;
mod effects;
mod engine;
mod gui;
mod layout;

use config::{parse_color, Config};
use effects::EFFECTS;
use std::process::ExitCode;

const HELP: &str = "vulcanglow - lights for the ROCCAT Vulcan II Mini

  vulcanglow                     open the window
  vulcanglow set EFFECT [RRGGBB] choose an effect (and colour) for the window or `run`
  vulcanglow key NAME RRGGBB     paint one key for the static effect
  vulcanglow run                 light the keyboard without a window, until stopped
  vulcanglow show xbox           play the Xbox start-up show once
  vulcanglow save                store the static colours in the keyboard itself
  vulcanglow preview EFFECT SEC  print one moment of an effect in the terminal
  vulcanglow info                show the keyboard's firmware version
  vulcanglow --version";

fn main() -> ExitCode {
    #[cfg(windows)]
    attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match command(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn effect(name: &str) -> Result<String, String> {
    EFFECTS.contains(&name).then(|| name.to_string()).ok_or(format!("Effects: {}", EFFECTS.join(", ")))
}
fn color(s: &str) -> Result<device::Rgb, String> {
    parse_color(s).ok_or(format!("Not a colour: {s} (use RRGGBB, like 14ff0a)"))
}

fn command(args: &[&str]) -> Result<(), String> {
    let saved = |c: Config| c.save().map_err(|e| e.to_string());
    match args {
        [] => gui::open(),
        ["run"] => {
            stop_on_signal();
            engine::run()
        }
        ["show", "xbox"] => {
            stop_on_signal();
            engine::xbox_show()
        }
        ["set", name] => saved(Config { effect: effect(name)?, ..Config::load() }),
        ["set", name, c] => {
            let (effect, color) = (effect(name)?, color(c)?);
            let old = Config::load();
            let keys = if effect == "static" { [color; layout::LEDS] } else { old.keys };
            saved(Config { effect, color, keys, ..old })
        }
        ["key", name, c] => {
            let led = layout::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name));
            let led = led.ok_or(format!("Keys: {}", layout::NAMES.join(" ")))?;
            let mut config = Config::load();
            config.keys[led] = color(c)?;
            saved(config)
        }
        ["save"] => device::Keyboard::open()?.save_static(&Config { effect: "static".into(), ..Config::load() }.frame(0.0)),
        ["preview", name, sec] => {
            let t = sec.parse().map_err(|_| "SEC must be a number")?;
            preview(&effects::render(&effect(name)?, t, Config::load().color, &Config::load().keys));
            Ok(())
        }
        ["info"] => {
            let (version, layout) = device::Keyboard::open()?.info()?;
            println!("ROCCAT Vulcan II Mini, firmware {}.{:02}, layout {layout}", version / 100, version % 100);
            Ok(())
        }
        ["--version" | "-V"] => {
            println!("vulcanglow {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn preview(frame: &device::Frame) {
    for row in layout::GRID {
        for led in row {
            let [r, g, b] = if led == layout::NA { [0; 3] } else { frame[led] };
            print!("\x1b[48;2;{r};{g};{b}m    ");
        }
        println!("\x1b[0m");
    }
}

/// Ctrl+C and `systemctl stop` end the program tidily, giving the lights back.
#[cfg(unix)]
fn stop_on_signal() {
    extern "C" fn stop(_: i32) {
        engine::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: the handler only sets an atomic flag, which is allowed in a signal handler.
    unsafe {
        signal(2, stop);
        signal(15, stop);
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(pid: u32) -> i32;
    fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
}

#[cfg(windows)]
fn stop_on_signal() {
    extern "system" fn stop(_: u32) -> i32 {
        engine::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
        1
    }
    // SAFETY: the handler only sets an atomic flag.
    unsafe { SetConsoleCtrlHandler(stop, 1) };
}

/// The Windows program has no console of its own, so print to the one it was started from.
#[cfg(windows)]
fn attach_console() {
    // SAFETY: plain call; it simply fails when there is no parent console.
    unsafe { AttachConsole(u32::MAX) };
}
