//! Physical key grid of the Vulcan II Mini. LED numbers and hardware slots follow OpenRGB
//! (RoccatVulcanKeyboardLayouts.h, GPL-2.0-or-later).
pub const LEDS: usize = 69;
pub const ROWS: usize = 5;
pub const COLS: usize = 15;
pub const NA: usize = 255;

/// LED number at each [row][column]; NA where there is no key.
pub const GRID: [[usize; COLS]; ROWS] = [
    [0, 6, 12, 13, 17, 22, 28, 29, 34, 39, 43, 49, 55, 60, 64],
    [1, 7, 14, 18, 19, 23, 30, 36, 35, 40, 44, 50, 56, 61, 65],
    [2, 8, 15, 20, 24, 25, 31, 37, 41, 45, 46, 51, 57, NA, 66],
    [3, 5, 9, 16, 21, 26, 27, 32, 38, 42, 47, 52, 58, 62, 67],
    [4, 10, 11, NA, NA, 33, NA, NA, NA, 48, 53, 54, 59, 63, 68],
];

/// Position of each LED inside the keyboard's own colour buffer.
pub const SLOT: [usize; LEDS] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28,
    29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 42, 43, 45, 46, 48, 49, 50, 51, 52, 53, 54, 55,
    56, 57, 58, 59, 60, 61, 62, 64, 65, 66, 68, 70, 71, 72, 73, 74, 75, 76,
];

pub const NAMES: [&str; LEDS] = [
    "Esc", "Tab", "Caps", "Shift", "Ctrl", "ISO", "1", "Q", "A", "Z", "Win", "Alt", "2", "3", "W", "S",
    "X", "4", "E", "R", "D", "C", "5", "T", "F", "G", "V", "B", "6", "7", "Y", "H", "N", "Space", "8",
    "I", "U", "J", "M", "9", "O", "K", ",", "0", "P", "L", ";", ".", "AltGr", "-", "[", "'", "/", "Fn",
    "RCtrl", "=", "]", "\\", "RShift", "Left", "Back", "Enter", "Up", "Down", "Del", "Home", "PgUp",
    "PgDn", "Right",
];

/// (column, row) of each LED on the grid. The space bar counts as the middle of the keyboard.
pub fn position(led: usize) -> (f32, f32) {
    for (r, row) in GRID.iter().enumerate() {
        if let Some(c) = row.iter().position(|&l| l == led) {
            return (if led == 33 { 5.5 } else { c as f32 }, r as f32);
        }
    }
    (7.0, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_led_is_on_the_grid_once_and_slots_are_unique() {
        let mut seen = [0; LEDS];
        GRID.iter().flatten().filter(|&&l| l != NA).for_each(|&l| seen[l] += 1);
        assert!(seen.iter().all(|&n| n == 1), "{seen:?}");
        assert!(SLOT.windows(2).all(|w| w[0] < w[1]));
        for (name, led) in [("X", 16), ("B", 27), ("O", 40)] {
            assert_eq!(NAMES[led], name);
        }
    }
}
