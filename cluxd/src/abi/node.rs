// Copyright 2026 seclususs
// SPDX-License-Identifier: GPL-3.0-only

use core::ffi::CStr;

use super::fault::{Fault, Outcome, check};
use super::raw;

#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Read,
    Write,
    ReadWrite,
}

impl Mode {
    const fn code(self) -> u32 {
        match self {
            Self::Read => raw::NODE_READ,
            Self::Write => raw::NODE_WRITE,
            Self::ReadWrite => raw::NODE_RDWR,
        }
    }
}

#[derive(Debug)]
pub struct Fd(i32);

impl Fd {
    pub(super) const fn adopt(fd: i32) -> Self {
        Self(fd)
    }

    pub const fn raw(&self) -> i32 {
        self.0
    }

    pub fn read(&self, buf: &mut [u8]) -> Outcome<usize> {
        // SAFETY: `buf` is a valid slice of memory with length `buf.len()`
        let got = unsafe { raw::clux_node_read(self.0, buf.as_mut_ptr().cast(), buf.len()) };
        size(got)
    }

    pub fn write(&self, buf: &[u8]) -> Outcome<usize> {
        // SAFETY: `buf` is a valid slice of memory with length `buf.len()`
        let done = unsafe { raw::clux_node_write(self.0, buf.as_ptr().cast(), buf.len()) };
        size(done)
    }
}

impl Drop for Fd {
    fn drop(&mut self) {
        // SAFETY: `self.0` is an owned descriptor managed by this RAII type
        unsafe { raw::clux_node_close(self.0) }
    }
}

fn size(ret: i32) -> Outcome<usize> {
    usize::try_from(check(ret)?).map_err(|_| Fault::Parse)
}

fn descriptor(ret: i32) -> Outcome<Fd> {
    check(ret).map(|_| Fd::adopt(ret))
}

pub fn open(path: &CStr, mode: Mode) -> Outcome<Fd> {
    // SAFETY: `path` is a nul-terminated C string.
    descriptor(unsafe { raw::clux_node_open(path.as_ptr(), mode.code()) })
}

pub fn slurp(path: &CStr, buf: &mut [u8]) -> Outcome<usize> {
    // SAFETY: `path` is a nul-terminated C string and `buf` is a valid buffer of length `buf.len()`
    size(unsafe { raw::clux_node_slurp(path.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) })
}

pub fn scan(dir: &CStr, buf: &mut [u8]) -> Outcome<usize> {
    // SAFETY: `dir` is a nul-terminated C string and `buf` is a valid buffer of length `buf.len()`
    size(unsafe { raw::clux_node_scan(dir.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) })
}

pub fn debugfs() -> Outcome<()> {
    check(raw::clux_node_debugfs()).map(|_| ())
}

pub fn devno(path: &CStr) -> Outcome<(u32, u32)> {
    let mut major = 0_u32;
    let mut minor = 0_u32;
    // SAFETY: `path` is a nul-terminated C string and out-pointers point to valid stack locations
    let ret = unsafe { raw::clux_node_devno(path.as_ptr(), &raw mut major, &raw mut minor) };
    check(ret).map(|_| (major, minor))
}

pub fn arm(path: &CStr, threshold_us: u32, window_us: u32) -> Outcome<Fd> {
    // SAFETY: `path` is a nul-terminated C string
    descriptor(unsafe { raw::clux_psi_arm(path.as_ptr(), threshold_us, window_us) })
}
