//! The window: choose an effect, colour, speed and brightness, or paint single keys.
use crate::config::Config;
use crate::effects::EFFECTS;
use crate::layout::{COLS, GRID, NA, NAMES, ROWS};
use crate::{device::Keyboard, engine};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

struct Window {
    config: Config,
    started: Instant,
    engine: Option<std::thread::JoinHandle<()>>,
    message: String,
}

fn start_engine() -> Option<std::thread::JoinHandle<()>> {
    engine::STOP.store(false, Relaxed);
    Some(std::thread::spawn(|| {
        if let Err(e) = engine::run() {
            *engine::STATUS.lock().unwrap() = e;
        }
    }))
}

pub fn open() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("vulcanglow")
            .with_inner_size([820.0, 480.0])
            .with_min_inner_size([620.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "vulcanglow",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(Window { config: Config::load(), started: Instant::now(), engine: start_engine(), message: String::new() }))
        }),
    )
    .map_err(|e| e.to_string())
}

impl Window {
    /// Ends the engine, which gives the keyboard its own lighting back.
    fn stop_engine(&mut self) {
        engine::STOP.store(true, Relaxed);
        if let Some(t) = self.engine.take() {
            let _ = t.join();
        }
    }

    fn keyboard(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let cell = width / COLS as f32;
        let (response, painter) = ui.allocate_painter(Vec2::new(width, cell * ROWS as f32), Sense::click_and_drag());
        let frame = self.config.frame(self.started.elapsed().as_secs_f32());
        let pointer = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked());
        for (r, row) in GRID.iter().enumerate() {
            for (c, &led) in row.iter().enumerate() {
                if led == NA {
                    continue;
                }
                // The space bar fills the gap around it.
                let (from, span) = if led == 33 { (3.0, 6.0) } else { (c as f32, 1.0) };
                let min = response.rect.min + Vec2::new(from * cell, r as f32 * cell);
                let rect = Rect::from_min_size(min, Vec2::new(span * cell, cell)).shrink(3.0);
                let [red, green, blue] = frame[led];
                painter.rect_filled(rect, 5.0, Color32::from_rgb(red, green, blue));
                painter.rect_stroke(rect, 5.0, Stroke::new(1.0, Color32::from_gray(70)), StrokeKind::Inside);
                let bright = red as u32 * 3 + green as u32 * 6 + blue as u32 > 1300;
                let ink = if bright { Color32::BLACK } else { Color32::from_gray(210) };
                painter.text(rect.center(), Align2::CENTER_CENTER, NAMES[led], FontId::proportional(cell * 0.24), ink);
                if pointer.is_some_and(|p| rect.contains(p)) {
                    self.config.effect = "static".into();
                    self.config.keys[led] = self.config.color;
                }
            }
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let before = self.config.clone();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                for name in EFFECTS {
                    if ui.selectable_label(self.config.effect == name, name).clicked() {
                        self.config.effect = name.into();
                        self.started = Instant::now();
                    }
                }
            });
            ui.add_space(8.0);
            self.keyboard(ui);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Colour");
                ui.color_edit_button_srgb(&mut self.config.color);
                if ui.button("Paint all keys").clicked() {
                    self.config.effect = "static".into();
                    self.config.keys = [self.config.color; crate::layout::LEDS];
                }
                ui.add(egui::Slider::new(&mut self.config.speed, 0.1..=4.0).text("Speed"));
                ui.add(egui::Slider::new(&mut self.config.brightness, 0.0..=1.0).text("Brightness"));
            });
            ui.label("Click or drag over keys to paint them with the chosen colour.");
            ui.add_space(8.0);
            let save = ui.button("Save static colours in the keyboard");
            if save.on_hover_text("They stay on without this program. Replaces the lighting stored in the current profile.").clicked() {
                self.stop_engine();
                let fixed = Config { effect: "static".into(), ..self.config.clone() };
                self.message = match Keyboard::open().and_then(|mut k| k.save_static(&fixed.frame(0.0))) {
                    Ok(()) => "Saved in the keyboard.".into(),
                    Err(e) => e,
                };
                self.engine = start_engine();
            }
            let status = engine::STATUS.lock().unwrap().clone();
            ui.label(status);
            ui.label(&self.message);
        });
        if self.config != before {
            if let Err(e) = self.config.save() {
                self.message = format!("Settings not saved: {e}");
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.stop_engine();
    }
}
