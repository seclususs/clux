// Copyright 2026 seclususs
// SPDX-License-Identifier: GPL-3.0-only

mod event;
mod fault;
mod input;
mod node;
mod proc;
mod raw;

use core::ffi::CStr;

pub use event::{Epoll, FAULT, PRIORITY, READ, Ready, drain, signals};
pub use fault::{Fault, Outcome};
pub use input::{
    CAP_ABSOLUTE, CAP_CONTACT, CAP_DIRECT, CAP_MULTITOUCH, CAP_POINTER, input_caps, input_drain,
    input_open,
};
pub use node::{Fd, Mode, arm, debugfs, devno, open, scan, slurp};
#[cfg_attr(test, allow(unused_imports))]
pub use proc::abort;
pub use proc::{
    clamp, cores, detach, ioprio, journal, limit, lock, lockmem, pin, realtime, root, sentinel,
    settle, shield, slack,
};

use fault::check;

pub fn compatible() -> bool {
    raw::clux_abi() == raw::VERSION
}

pub fn now_us() -> u64 {
    raw::clux_clock_us()
}

pub fn prop(key: &CStr, buf: &mut [u8]) -> Outcome<usize> {
    // SAFETY: `key` is a nul-terminated C string and `buf` is a valid slice
    let got = unsafe { raw::clux_prop_get(key.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    usize::try_from(check(got)?).map_err(|_| Fault::Parse)
}

pub fn sink(path: &CStr, cap: u32) -> Outcome<()> {
    // SAFETY: `path` is a nul-terminated C string
    check(unsafe { raw::clux_log_open(path.as_ptr(), cap) }).map(|_| ())
}

#[cfg(not(test))]
pub fn note(level: u32, msg: &CStr) {
    // SAFETY: `msg` is a nul-terminated C string
    unsafe { raw::clux_log(level, msg.as_ptr()) }
}

#[cfg(not(test))]
pub fn note_num(level: u32, msg: &CStr, value: i64) {
    // SAFETY: `msg` is a nul-terminated C string
    unsafe { raw::clux_log_num(level, msg.as_ptr(), value) }
}

#[cfg(test)]
#[allow(clippy::missing_const_for_fn)]
pub fn note(_level: u32, _msg: &CStr) {}

#[cfg(test)]
#[allow(clippy::missing_const_for_fn)]
pub fn note_num(_level: u32, _msg: &CStr, _value: i64) {}
