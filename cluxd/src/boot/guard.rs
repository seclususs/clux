// Copyright 2026 seclususs
// SPDX-License-Identifier: GPL-3.0-only

use core::ffi::CStr;

use crate::abi::{self, Fd, Outcome};
use crate::log::{self, Level};
use crate::sysfs::probe;

const LOCK: &CStr = c"/data/adb/cluxd/cluxd.lock";
const LOCK_FALLBACK: &CStr = c"/data/local/tmp/cluxd.lock";
const LOG: &CStr = c"/data/adb/cluxd/cluxd.log";
const LOG_FALLBACK: &CStr = c"/data/local/tmp/cluxd.log";
const LOCK_WAIT_MS: u32 = 3_000;
const LOG_CAP: u32 = 65_536;
const PRIORITY: u32 = 1;
const UTIL_MAX: u32 = 102;
const SLACK_NS: u64 = 50_000_000;

fn try_paths<T>(
    primary: &CStr,
    fallback: &CStr,
    mut op: impl FnMut(&CStr) -> Outcome<T>,
) -> Outcome<T> {
    match op(primary) {
        Err(fault) if fault.missing() => op(fallback),
        other => other,
    }
}

pub fn claim() -> Outcome<Fd> {
    try_paths(LOCK, LOCK_FALLBACK, |path| abi::lock(path, LOCK_WAIT_MS))
}

pub fn persist() {
    let result = try_paths(LOG, LOG_FALLBACK, |path| abi::sink(path, LOG_CAP));
    report(result, c"log file unavailable");
}

pub fn harden() {
    report(abi::shield(), c"oom shield failed");
    report(abi::limit(), c"resource limits failed");
    if let Some(mask) = probe::cores() {
        report(abi::pin(mask), c"cpu affinity failed");
    }
    report(abi::sentinel(), c"sentinel failed");
    report(abi::ioprio(), c"io priority failed");
    report(abi::clamp(UTIL_MAX), c"utilization clamp failed");
    if abi::realtime(PRIORITY).is_err() {
        log::warn(c"realtime policy failed, using timer slack");
        report(abi::slack(SLACK_NS), c"timer slack failed");
    }
    report(abi::lockmem(), c"memory lock failed");
}

fn report(result: Outcome<()>, what: &CStr) {
    if let Err(fault) = result {
        log::num(Level::Warn, what, fault.code());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::Fault;

    #[test]
    fn fallback_runs_only_when_primary_directory_is_missing() {
        let mut calls = 0_u8;
        let ok = try_paths(LOCK, LOCK_FALLBACK, |path| {
            calls += 1;
            assert_eq!(path, LOCK);
            Ok(7_u8)
        });
        assert_eq!((ok, calls), (Ok(7), 1));

        let mut saw_primary = false;
        let mut saw_fallback = false;
        let mut count = 0_usize;
        let fb = try_paths(LOCK, LOCK_FALLBACK, |path| {
            count += 1;
            if count == 1 {
                saw_primary = path == LOCK;
                Err(Fault::errno(-2))
            } else {
                saw_fallback = path == LOCK_FALLBACK;
                Ok(9_u8)
            }
        });
        assert_eq!(
            (fb, count, saw_primary, saw_fallback),
            (Ok(9), 2, true, true)
        );

        let mut err_calls = 0_u8;
        let denied = try_paths(LOCK, LOCK_FALLBACK, |_| {
            err_calls += 1;
            Err::<u8, _>(Fault::errno(-1))
        });
        assert_eq!((denied, err_calls), (Err(Fault::Errno(1)), 1));
    }
}
