//! Lighting effects: pure functions from time to one colour per key.
use crate::device::{Frame, Rgb};
use crate::layout::{position, COLS};
use std::f32::consts::TAU;

pub const EFFECTS: [&str; 7] = ["static", "breathe", "wave", "rainbow", "ripple", "matrix", "xbox"];
/// Length of the Xbox show, matching the start-up video.
pub const XBOX_SECONDS: f32 = 11.0;

const LIME: Rgb = [120, 230, 10];
const GREEN: Rgb = [20, 255, 10];

fn scale(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k.clamp(0.0, 1.0)) as u8)
}
fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k) as u8)
}
fn max(a: Rgb, b: Rgb) -> Rgb {
    std::array::from_fn(|i| a[i].max(b[i]))
}
fn hue(h: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h.rem_euclid(1.0) * 6.0) % 6.0;
        (255.0 * (1.0 - k.min(4.0 - k).clamp(0.0, 1.0))) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}
fn noise(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    ((x ^ (x >> 13)) & 0xffff) as f32 / 65535.0
}
fn ramp(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

pub fn render(effect: &str, t: f32, color: Rgb, painted: &Frame) -> Frame {
    std::array::from_fn(|led| {
        let (x, y) = position(led);
        match effect {
            "breathe" => scale(color, 0.08 + 0.92 * (0.5 - 0.5 * (t * TAU / 4.0).cos())),
            "wave" => scale(color, 0.1 + 0.9 * (0.5 + 0.5 * ((x + y * 0.5) * 0.55 - t * 3.0).sin()).powi(2)),
            "rainbow" => hue((x + y * 0.4) / COLS as f32 - t * 0.25),
            "ripple" => {
                let d = (x - 7.0).hypot((y - 2.0) * 1.6);
                let ring = (d - (t % 2.0) * 6.0).abs();
                scale(color, 0.06 + (1.0 - ring / 1.6).max(0.0))
            }
            "matrix" => {
                // Each column drops at its own pace, with a bright head and a fading tail.
                let c = x as u32;
                let head = (t * (2.5 + 3.0 * noise(c)) + noise(c + 99) * 9.0) % 9.0;
                let behind = head - y;
                if (0.0..1.0).contains(&behind) {
                    mix(color, [255; 3], 0.45)
                } else {
                    scale(color, if behind > 0.0 { 0.75 - behind * 0.2 } else { 0.0 })
                }
            }
            "xbox" => xbox(led, x, y, t),
            _ => painted[led],
        }
    })
}

/// Glow of the blob over time, read off the brightness of the start-up video.
const PULSE: [(f32, f32); 17] = [
    (0.0, 0.0), (0.45, 0.1), (0.95, 0.9), (1.15, 0.15), (1.7, 0.2), (1.9, 0.6), (2.15, 0.3), (2.65, 0.6),
    (2.85, 0.4), (3.25, 0.7), (3.4, 0.5), (3.58, 0.9), (3.75, 0.55), (4.6, 0.7), (4.8, 1.0), (5.25, 0.7), (5.8, 1.0),
];

fn pulse(t: f32) -> f32 {
    PULSE.windows(2).find(|w| t < w[1].0).map_or(1.0, |w| {
        w[0].1 + (w[1].1 - w[0].1) * ramp(t, w[0].0, w[1].0)
    })
}

fn xbox(led: usize, x: f32, y: f32, t: f32) -> Rgb {
    let (dx, dy) = (x - 7.0, y - 2.0);
    // How close a key is to an X drawn across the board; `w` is its half width in keys.
    let cross = |w: f32| {
        let off = (dx.abs() * 2.0 / w - dy.abs()).abs();
        if dx.abs() > w + 0.5 { 0.0 } else { (1.25 - off).clamp(0.0, 1.0) }
    };
    let c = if t < 5.8 {
        // The green blob: it throbs in the middle, wobbles and spits sparks.
        let p = pulse(t);
        let reach = 1.0 + p * 3.6 + 0.5 * (dy.atan2(dx) * 3.0 + t * 7.0).sin();
        let glow = (1.0 - (dx * 0.8).hypot(dy * 1.5) / reach).max(0.0);
        let hot = mix(GREEN, [220, 255, 110], ramp(t, 2.5, 5.8) * glow);
        let spark = noise(led as u32 + (t * 14.0) as u32 * 131) > 0.985 - 0.05 * ramp(t, 3.0, 5.8);
        let machine = scale([0, 60, 5], ramp(t, 1.5, 4.5) * (0.5 + 0.5 * (x * 0.9 + t * 2.0).sin()));
        max(max(scale(hot, glow * (0.35 + p)), machine), if spark && t > 1.5 { scale(GREEN, 0.6) } else { [0; 3] })
    } else if t < 6.75 {
        // It bursts: a white-hot front runs outwards and leaves lime behind.
        let front = ramp(t, 5.8, 6.25) * 10.0;
        let d = dx.hypot(dy * 1.5);
        let lit = mix([235, 255, 170], LIME, ramp(t, 6.2, 6.75));
        let out = if d < front { lit } else { scale(GREEN, 0.4) };
        scale(out, 1.0 - 0.8 * ramp(t, 6.45, 6.75) * (1.0 - cross(7.0)))
    } else {
        // The X, which shrinks as the logo does, then the word lands on the X, B and O keys.
        let w = 7.0 - 3.0 * ramp(t, 8.0, 8.15);
        let shine = 0.75 + 0.25 * ((x * 0.6 - t * 5.0).sin());
        let base = scale(LIME, cross(w) * shine);
        let landing = scale(GREEN, (1.0 - (y - 4.0 + ramp(t, 8.45, 8.85) * 6.0).abs() / 1.5).max(0.0) * f32::from((8.45..8.9).contains(&t)));
        let word = [16, 27, 40].contains(&led) && t > 8.8;
        if word { mix([255; 3], GREEN, ramp(t, 8.8, 9.3)) } else { max(scale(base, if t > 8.8 { 0.35 } else { 1.0 }), landing) }
    };
    scale(c, 1.0 - ramp(t, 10.45, 10.85))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LEDS;
    fn sum(t: f32) -> u32 {
        render("xbox", t, [0; 3], &[[0; 3]; LEDS]).iter().flatten().map(|&v| v as u32).sum()
    }
    #[test]
    fn xbox_show_starts_and_ends_dark_and_peaks_at_the_burst() {
        assert!(sum(0.0) < 200);
        assert_eq!(sum(XBOX_SECONDS), 0);
        assert!(sum(6.3) > 3 * sum(3.0));
        assert!((0..1100).all(|i| sum(i as f32 / 100.0) <= sum(6.25) + 9000));
    }
    #[test]
    fn xbox_show_is_always_green() {
        for i in 0..1100 {
            for [r, g, b] in render("xbox", i as f32 / 100.0, [0; 3], &[[0; 3]; LEDS]) {
                assert!(g >= r && g >= b);
            }
        }
    }
    #[test]
    fn hues() {
        assert_eq!([hue(0.0), hue(1.0 / 3.0), hue(2.0 / 3.0)], [[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
    }
}
