//! Milliseconds since the start: the page's start in the browser (`performance.now()`, counted from
//! the navigation), the process's creation on Windows. The timing line reads from here, so its
//! numbers include everything a visitor waits for: download, wasm start, fonts, the icon file.

/// Milliseconds since the page (browser) or the process (desktop) started.
pub fn since_start_ms() -> f64 {
    imp::since_start_ms()
}

#[cfg(target_os = "emscripten")]
mod imp {
    unsafe extern "C" {
        fn emscripten_get_now() -> f64;
    }

    pub fn since_start_ms() -> f64 {
        // SAFETY: no arguments; emscripten's performance.now().
        unsafe { emscripten_get_now() }
    }
}

#[cfg(windows)]
mod imp {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(process: isize, creation: *mut FileTime, exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GetSystemTimePreciseAsFileTime(now: *mut FileTime);
    }

    fn ticks(t: FileTime) -> u64 {
        (u64::from(t.high) << 32) | u64::from(t.low)
    }

    pub fn since_start_ms() -> f64 {
        let (mut created, mut exit, mut kernel, mut user, mut now) = Default::default();
        // SAFETY: valid out pointers; the pseudo handle of this process.
        unsafe {
            if GetProcessTimes(GetCurrentProcess(), &mut created, &mut exit, &mut kernel, &mut user) == 0 {
                return super::fallback();
            }
            GetSystemTimePreciseAsFileTime(&mut now);
        }
        // FILETIME counts 100 ns.
        ticks(now).saturating_sub(ticks(created)) as f64 / 10_000.0
    }
}

#[cfg(not(any(windows, target_os = "emscripten")))]
mod imp {
    pub fn since_start_ms() -> f64 {
        super::fallback()
    }
}

/// From the first call (the app's start) where the process's creation time is not available.
#[allow(dead_code)]
fn fallback() -> f64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}
