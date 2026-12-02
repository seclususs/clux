// Copyright 2026 seclususs
// SPDX-License-Identifier: GPL-3.0-only

use core::ffi::CStr;

use super::policy::{self, Source};
use crate::abi::{self, Fault, Fd, Mode, Outcome};
use crate::event::slot::{Cause, Unit};
use crate::psi::{Bus, Screen};
use crate::sysfs::path::Path;

const BACKLIGHTS: &CStr = c"/sys/class/backlight";
const LEDS: &CStr = c"/sys/class/leds";
const DRM: &CStr = c"/sys/class/drm";
const BLANK: &CStr = c"/sys/class/graphics/fb0/blank";
const LIST_CAP: usize = 512;
const READ_CAP: usize = 16;
const PANELS: usize = 4;

type Panels = [Option<Fd>; PANELS];
type Filter = fn(&[u8]) -> bool;

struct Probe {
    dir: &'static CStr,
    prefix: &'static [u8],
    suffix: &'static [u8],
    source: Source,
    keep: Option<Filter>,
}

const PROBES: [Probe; 4] = [
    Probe {
        dir: BACKLIGHTS,
        prefix: b"/sys/class/backlight/",
        suffix: b"/brightness",
        source: Source::Backlight,
        keep: None,
    },
    Probe {
        dir: LEDS,
        prefix: b"/sys/class/leds/",
        suffix: b"/brightness",
        source: Source::Backlight,
        keep: Some(is_display_led),
    },
    Probe {
        dir: DRM,
        prefix: b"/sys/class/drm/",
        suffix: b"/dpms",
        source: Source::DrmDpms,
        keep: Some(is_drm_connector),
    },
    Probe {
        dir: DRM,
        prefix: b"/sys/class/drm/",
        suffix: b"/enabled",
        source: Source::DrmEnabled,
        keep: Some(is_drm_connector),
    },
];

#[derive(Debug)]
pub struct Governor {
    source: Source,
    panels: Panels,
}

fn is_lit(fd: &Fd, source: Source) -> Option<bool> {
    let mut buf = [0_u8; READ_CAP];
    let got = fd.read(&mut buf).ok()?;
    policy::lit(source, buf.get(..got)?)
}

fn open_panel(prefix: &[u8], name: &[u8], suffix: &[u8], source: Source) -> Option<Fd> {
    let path = Path::<96>::new().push(prefix)?.push(name)?.push(suffix)?;

    abi::open(path.cstr()?, Mode::Read)
        .ok()
        .filter(|fd| is_lit(fd, source).is_some())
}

fn scan_panels(probe: &Probe) -> Panels {
    let mut panels = Panels::default();
    let mut names = [0_u8; LIST_CAP];

    let Some(listed) = abi::scan(probe.dir, &mut names)
        .ok()
        .and_then(|used| names.get(..used))
    else {
        return panels;
    };

    let found = listed
        .split(|&byte| byte == 0)
        .filter(|name| !name.is_empty() && probe.keep.is_none_or(|keep| keep(name)))
        .filter_map(|name| open_panel(probe.prefix, name, probe.suffix, probe.source));

    for (slot, fd) in panels.iter_mut().zip(found) {
        *slot = Some(fd);
    }

    panels
}

fn is_display_led(name: &[u8]) -> bool {
    if name == b"lcd-backlight" || name == b"wled" {
        return true;
    }

    name.ends_with(b"backlight")
        && !name.starts_with(b"button")
        && !name.starts_with(b"keyboard")
        && !name.starts_with(b"kbd")
}

fn is_drm_connector(name: &[u8]) -> bool {
    name.starts_with(b"card") && name.contains(&b'-')
}

fn blank() -> Option<Fd> {
    abi::open(BLANK, Mode::Read)
        .ok()
        .filter(|fd| is_lit(fd, Source::Blank).is_some())
}

impl Unit for Governor {
    const STARTED: &'static CStr = c"display monitor online";
    const FAILED: &'static CStr = c"display monitor stopped, fault";

    fn spawn(_now_us: u64) -> Outcome<Self> {
        for probe in &PROBES {
            let panels = scan_panels(probe);
            if panels.iter().flatten().next().is_some() {
                return Ok(Self {
                    source: probe.source,
                    panels,
                });
            }
        }

        let fd = blank().ok_or(Fault::Absent)?;
        Ok(Self {
            source: Source::Blank,
            panels: [Some(fd), None, None, None],
        })
    }

    fn watch(&self) -> Option<&Fd> {
        None
    }

    fn tick(&mut self, now_us: u64, bus: &mut Bus, _cause: Cause) -> Outcome<u64> {
        let mut readable = false;
        let mut lit = false;

        for on in self
            .panels
            .iter()
            .flatten()
            .filter_map(|fd| is_lit(fd, self.source))
        {
            readable = true;
            lit |= on;
        }

        if !readable {
            return Err(Fault::Parse);
        }

        let screen = policy::screen(lit);
        bus.screen = screen;
        Ok(now_us.saturating_add(policy::next_us(screen)))
    }

    fn retire(&mut self) {}

    fn vacate(bus: &mut Bus) {
        bus.screen = Screen::On;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_led_filter_keeps_panels_and_skips_keyboards() {
        assert!(is_display_led(b"lcd-backlight"));
        assert!(is_display_led(b"wled"));
        assert!(is_display_led(b"panel0-backlight"));
        assert!(!is_display_led(b"button-backlight"));
        assert!(!is_display_led(b"keyboard-backlight"));
        assert!(!is_display_led(b"kbd_backlight"));
        assert!(!is_display_led(b"torch"));
    }

    #[test]
    fn drm_connector_filter_requires_connector_suffix() {
        assert!(is_drm_connector(b"card0-DSI-1"));
        assert!(!is_drm_connector(b"card0"));
        assert!(!is_drm_connector(b"renderD128"));
    }
}
