// Copyright 2026 seclususs
// SPDX-License-Identifier: GPL-3.0-only

use crate::psi::Screen;
use crate::sysfs::lexer;

const LIT_INTERVAL_US: u64 = 2_000_000;
const DARK_INTERVAL_US: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Backlight,
    Blank,
    DrmDpms,
    DrmEnabled,
}

pub const fn lit(source: Source, level: u64) -> bool {
    match source {
        Source::Backlight | Source::DrmDpms | Source::DrmEnabled => level > 0,
        Source::Blank => level == 0,
    }
}

pub fn parse_lit(source: Source, text: &[u8]) -> Option<bool> {
    match source {
        Source::Backlight | Source::Blank => lexer::uint(text).map(|level| lit(source, level)),
        Source::DrmDpms => match text.trim_ascii() {
            b"On" => Some(true),
            b"Standby" | b"Suspend" | b"Off" => Some(false),
            _ => None,
        },
        Source::DrmEnabled => match text.trim_ascii() {
            b"enabled" => Some(true),
            b"disabled" => Some(false),
            _ => None,
        },
    }
}

pub const fn screen(lit: bool) -> Screen {
    if lit { Screen::On } else { Screen::Off }
}

pub const fn next_us(screen: Screen) -> u64 {
    match screen {
        Screen::On => LIT_INTERVAL_US,
        Screen::Off => DARK_INTERVAL_US,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backlight_above_zero_means_the_panel_is_lit() {
        assert!(lit(Source::Backlight, 1), "dimmest level");
        assert!(lit(Source::Backlight, 255), "full level");
        assert!(!lit(Source::Backlight, 0), "backlight off");
    }

    #[test]
    fn only_the_unblanked_level_means_the_panel_is_lit() {
        assert!(lit(Source::Blank, 0), "FB_BLANK_UNBLANK");
        for level in 1..=4 {
            assert!(!lit(Source::Blank, level), "blank level {level}");
        }
    }

    #[test]
    fn the_screen_follows_the_panel() {
        assert_eq!(screen(true), Screen::On, "lit panel");
        assert_eq!(screen(false), Screen::Off, "dark panel");
    }

    #[test]
    fn a_dark_screen_is_watched_for_waking_at_least_as_often() {
        assert!(
            next_us(Screen::Off) <= next_us(Screen::On),
            "waking must be noticed quickly"
        );
    }

    #[test]
    fn drm_and_led_sysfs_states_are_parsed() {
        assert_eq!(parse_lit(Source::Backlight, b"128\n"), Some(true));
        assert_eq!(parse_lit(Source::Backlight, b"0\n"), Some(false));
        assert_eq!(parse_lit(Source::Blank, b"0\n"), Some(true));
        assert_eq!(parse_lit(Source::Blank, b"1\n"), Some(false));
        assert_eq!(parse_lit(Source::Blank, b""), None);
        assert_eq!(parse_lit(Source::DrmDpms, b"On\n"), Some(true));
        assert_eq!(parse_lit(Source::DrmDpms, b"Off\n"), Some(false));
        assert_eq!(parse_lit(Source::DrmDpms, b"Standby\n"), Some(false));
        assert_eq!(parse_lit(Source::DrmDpms, b"Suspend\n"), Some(false));
        assert_eq!(parse_lit(Source::DrmDpms, b"bad\n"), None);
        assert_eq!(parse_lit(Source::DrmEnabled, b"enabled\n"), Some(true));
        assert_eq!(parse_lit(Source::DrmEnabled, b"disabled\n"), Some(false));
        assert_eq!(parse_lit(Source::DrmEnabled, b""), None);
    }
}
