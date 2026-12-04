//! File > Open icons…: the system's file dialog on the desktop (on its own thread, the window keeps
//! drawing), the browser's file input on the web. The picked files wait here until the UI thread
//! takes them; `waker` tells it they are in.

use std::sync::Mutex;

use drawnui::prelude::*;

/// Files picked and not taken yet: their names and bytes.
static PICKED: Mutex<Option<Vec<(String, Vec<u8>)>>> = Mutex::new(None);
/// Who to wake when files are in: the control whose `on_props_changed` takes them.
static WAKE: Mutex<Option<(Waker, ControlId)>> = Mutex::new(None);

pub fn set_wake(waker: Waker, id: ControlId) {
    *WAKE.lock().unwrap() = Some((waker, id));
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn open() {}

/// The files picked since the last call.
pub fn take() -> Option<Vec<(String, Vec<u8>)>> {
    PICKED.lock().ok()?.take()
}

#[allow(dead_code)]
fn deliver(files: Vec<(String, Vec<u8>)>) {
    *PICKED.lock().unwrap() = Some(files);
    if let Some((waker, id)) = &*WAKE.lock().unwrap() {
        waker.invalidate(*id, Dirty::APPLY);
    }
}

#[allow(dead_code)]
const EXTENSIONS: [&str; 4] = ["svg", "zip", "ttf", "otf"];

/// Whether this platform has a picker yet (phones: not yet, the line is dimmed).
pub const AVAILABLE: bool = cfg!(any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "emscripten"));

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
pub fn open() {
    std::thread::spawn(|| {
        let Some(paths) = rfd::FileDialog::new().set_title("Open icons").add_filter("SVG icons, ZIP of SVGs, icon font", &EXTENSIONS).pick_files() else { return };
        let files = paths.iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), std::fs::read(p).ok()?))).collect();
        deliver(files);
    });
}

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn emscripten_run_script(script: *const std::ffi::c_char);
}

/// The browser's file input, several files at once. Called from a menu line: the click is the user
/// gesture the browser asks for. iOS greys out types it does not know, so it gets no filter.
#[cfg(target_os = "emscripten")]
pub fn open() {
    let accept = EXTENSIONS.map(|x| format!(".{x}")).join(",");
    let script = format!(
        "(() => {{ const input = document.createElement('input'); input.type = 'file'; input.multiple = true;
          const ios = /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
          if (!ios) input.accept = '{accept}';
          input.style.cssText = 'position:fixed;left:-1000px;top:0;width:1px;height:1px;opacity:0';
          document.querySelectorAll('input[data-drawnicons-pick]').forEach((old) => old.remove());
          input.dataset.drawniconsPick = '1'; document.body.appendChild(input);
          input.oncancel = () => input.remove();
          input.onchange = async () => {{
            const files = [...(input.files || [])]; input.remove(); window.focus();
            for (let i = 0; i < files.length; i++) {{
              const bytes = new Uint8Array(await files[i].arrayBuffer());
              const name = new TextEncoder().encode(files[i].name);
              const at = _drawnicons_alloc(bytes.length); HEAPU8.set(bytes, at);
              const nameAt = _drawnicons_alloc(name.length); HEAPU8.set(name, nameAt);
              _drawnicons_file_picked(at, bytes.length, nameAt, name.length, i === files.length - 1 ? 1 : 0);
            }}
          }};
          input.click(); }})()"
    );
    let script = std::ffi::CString::new(script).expect("no NUL in the script");
    unsafe { emscripten_run_script(script.as_ptr()) };
}

/// The page's files, gathered until the last one.
#[cfg(target_os = "emscripten")]
static GATHERED: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

/// For the page: `len` bytes of wasm memory to copy a picked file into; `drawnicons_file_picked`
/// takes them back.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub extern "C" fn drawnicons_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// For the page: one picked file's bytes and name, each from `drawnicons_alloc`; `last` 1 on the
/// last file of the pick.
#[cfg(target_os = "emscripten")]
#[unsafe(no_mangle)]
pub extern "C" fn drawnicons_file_picked(bytes: *mut u8, len: usize, name: *mut u8, name_len: usize, last: i32) {
    let take = |at: *mut u8, len: usize| unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len)) }.into_vec();
    let bytes = take(bytes, len);
    let name = String::from_utf8_lossy(&take(name, name_len)).into_owned();
    let mut gathered = GATHERED.lock().unwrap();
    gathered.push((name, bytes));
    if last != 0 {
        deliver(std::mem::take(&mut *gathered));
    }
}
