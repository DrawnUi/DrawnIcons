//! Saving an exported file: into Pictures/DrawnUI on the desktop (the path comes back for the
//! toast), a download in the browser (the page's `drawnIconsSave` turns the bytes into a file).

/// Saves `bytes` as `file`. `Ok(Some(path))`: written there; `Ok(None)`: handed to the browser.
pub fn save(file: &str, mime: &str, bytes: &[u8]) -> Result<Option<String>, String> {
    imp::save(file, mime, bytes)
}

#[cfg(target_os = "emscripten")]
mod imp {
    use std::ffi::CString;

    unsafe extern "C" {
        fn emscripten_run_script(script: *const std::ffi::c_char);
    }

    pub fn save(file: &str, mime: &str, bytes: &[u8]) -> Result<Option<String>, String> {
        // The page reads the bytes from the wasm memory while this call runs (index.html).
        let script = format!("drawnIconsSave({}, {}, {:?}, {:?})", bytes.as_ptr() as usize, bytes.len(), file, mime);
        let script = CString::new(script).map_err(|e| e.to_string())?;
        // SAFETY: a valid C string; the script runs synchronously while `bytes` is alive.
        unsafe { emscripten_run_script(script.as_ptr()) };
        Ok(None)
    }
}

#[cfg(not(target_os = "emscripten"))]
mod imp {
    pub fn save(file: &str, _mime: &str, bytes: &[u8]) -> Result<Option<String>, String> {
        let folder = crate::app_menu::pictures_folder().ok_or("no Pictures folder")?.join("DrawnUI");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join(file);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Some(path.display().to_string()))
    }
}
