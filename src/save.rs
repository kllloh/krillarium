//! Where a saved tank lives: a file on desktop, local storage on the web.
//! What is in it is decided by `Sim::to_text` and `Sim::from_text`.

#[cfg(not(target_arch = "wasm32"))]
mod place {
    use std::path::PathBuf;

    thread_local!(static FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    pub fn full() -> Option<bool> {
        Some(FULL.get())
    }
    pub fn flip() -> bool {
        FULL.set(!FULL.get());
        macroquad::window::set_fullscreen(FULL.get());
        true
    }
    pub fn density() -> f32 {
        macroquad::window::screen_dpi_scale()
    }
    /// Only pretended, to see the layout for phones.
    pub fn touch() -> bool {
        std::env::args().any(|a| a == "--touch")
    }

    fn file() -> Option<PathBuf> {
        let dir = if cfg!(windows) {
            PathBuf::from(std::env::var_os("APPDATA")?)
        } else if let Some(d) = std::env::var_os("XDG_DATA_HOME") {
            PathBuf::from(d)
        } else {
            PathBuf::from(std::env::var_os("HOME")?).join(".local/share")
        };
        Some(dir.join("krillarium").join("tank.txt"))
    }
    pub fn load() -> Option<String> {
        std::fs::read_to_string(file()?).ok()
    }
    pub fn store(text: &str) -> bool {
        let Some(path) = file() else { return false };
        // Write beside the old save and swap, so a crash cannot leave half a tank.
        let fresh = path.with_extension("new");
        std::fs::create_dir_all(path.parent().unwrap()).is_ok()
            && std::fs::write(&fresh, text).is_ok()
            && std::fs::rename(&fresh, &path).is_ok()
    }
}

#[cfg(target_arch = "wasm32")]
mod place {
    // Provided by docs/save.js.
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn krill_store(ptr: *const u8, len: u32) -> u32;
        fn krill_load_size() -> u32;
        fn krill_load(ptr: *mut u8, len: u32);
        fn krill_touch() -> u32;
        fn krill_density() -> f32;
        fn krill_full() -> u32;
        fn krill_flip();
    }
    /// Is the picture on the full screen? `None` if there is no browser to hide.
    pub fn full() -> Option<bool> {
        match unsafe { krill_full() } {
            1 => Some(true),
            3 => None,
            _ => Some(false),
        }
    }
    /// Fill the screen, or stop. False if this browser never can.
    pub fn flip() -> bool {
        let can = unsafe { krill_full() } < 2;
        if can {
            unsafe { krill_flip() }
        }
        can
    }
    /// Real pixels per page pixel just now. The engine only asks once.
    pub fn density() -> f32 {
        unsafe { krill_density() }.clamp(0.25, 8.0)
    }
    /// Is this a phone or a tablet?
    pub fn touch() -> bool {
        unsafe { krill_touch() != 0 }
    }
    /// Lets the loader check that save.js and the game belong together.
    #[no_mangle]
    extern "C" fn krillarium_save_crate_version() -> u32 {
        1
    }
    pub fn load() -> Option<String> {
        unsafe {
            let n = krill_load_size();
            if n == 0 {
                return None;
            }
            let mut buf = vec![0u8; n as usize];
            krill_load(buf.as_mut_ptr(), n);
            String::from_utf8(buf).ok()
        }
    }
    pub fn store(text: &str) -> bool {
        unsafe { krill_store(text.as_ptr(), text.len() as u32) == 1 }
    }
}

pub use place::{density, flip, full, load, store, touch};
