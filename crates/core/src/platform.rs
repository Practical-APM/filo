//! OS abstraction traits: macOS-first implementation, Windows cleanly stubbed via `cfg`.

use std::path::Path;

/// Platform-specific drag-and-drop and hotkey capability descriptor.
pub trait PlatformCapabilities {
    fn default_hotkey(&self) -> &'static str;
    fn default_index_roots(&self) -> Vec<&'static str>;
    fn supports_native_drag_out(&self) -> bool;
}

/// Active platform implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct CurrentPlatform;

#[cfg(target_os = "macos")]
impl PlatformCapabilities for CurrentPlatform {
    fn default_hotkey(&self) -> &'static str {
        "Option+Space"
    }

    fn default_index_roots(&self) -> Vec<&'static str> {
        vec!["Desktop", "Documents", "Downloads"]
    }

    fn supports_native_drag_out(&self) -> bool {
        true
    }
}

#[cfg(target_os = "windows")]
impl PlatformCapabilities for CurrentPlatform {
    fn default_hotkey(&self) -> &'static str {
        "Alt+Space"
    }

    fn default_index_roots(&self) -> Vec<&'static str> {
        vec!["Desktop", "Documents", "Downloads"]
    }

    fn supports_native_drag_out(&self) -> bool {
        false // Stubbed until post-macOS v1 Windows verification
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl PlatformCapabilities for CurrentPlatform {
    fn default_hotkey(&self) -> &'static str {
        "Alt+Space"
    }

    fn default_index_roots(&self) -> Vec<&'static str> {
        vec!["Desktop", "Documents", "Downloads"]
    }

    fn supports_native_drag_out(&self) -> bool {
        false
    }
}

/// Verify a file path exists and is readable without modifying it.
pub fn verify_readable(path: &Path) -> bool {
    std::fs::File::open(path).is_ok()
}
