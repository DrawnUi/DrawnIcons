//! Saving an exported file: into Pictures/DrawnUI on the desktop (the path comes back for the
//! toast), a download in the browser, the share sheet on iOS (the page's `drawnIconsSave`).

/// Saves `bytes` as `file`.
pub fn save(file: &str, mime: &str, bytes: &[u8]) -> Result<Saved, String> {
    imp::save(file, mime, bytes)
}

/// Where an export went.
pub enum Saved {
    /// A file on this machine.
    At(String),
    /// The browser downloads it.
    #[allow(dead_code)]
    Downloaded,
    /// The share sheet is open with it (iOS): the visitor picks where it goes.
    #[allow(dead_code)]
    Shared,
}

#[cfg(target_os = "emscripten")]
mod imp {
    use std::ffi::CString;

    unsafe extern "C" {
        fn emscripten_run_script_int(script: *const std::ffi::c_char) -> i32;
    }

    pub fn save(file: &str, mime: &str, bytes: &[u8]) -> Result<super::Saved, String> {
        // The page reads the bytes from the wasm memory while this call runs (index.html); it
        // answers 1 when it handed the file to the share sheet (iOS), 0 when the browser downloads it.
        let script = format!("drawnIconsSave({}, {}, {:?}, {:?})", bytes.as_ptr() as usize, bytes.len(), file, mime);
        let script = CString::new(script).map_err(|e| e.to_string())?;
        // SAFETY: a valid C string; the script runs synchronously while `bytes` is alive.
        let shared = unsafe { emscripten_run_script_int(script.as_ptr()) } == 1;
        Ok(if shared { super::Saved::Shared } else { super::Saved::Downloaded })
    }
}

#[cfg(not(target_os = "emscripten"))]
mod imp {
    pub fn save(file: &str, _mime: &str, bytes: &[u8]) -> Result<super::Saved, String> {
        let folder = crate::app_menu::pictures_folder().ok_or("no Pictures folder")?.join("DrawnUI");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join(file);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(super::Saved::At(path.display().to_string()))
    }
}
