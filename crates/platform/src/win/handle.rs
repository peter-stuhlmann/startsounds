//! RAII wrapper for Win32 handles.

use windows::Win32::Foundation::{CloseHandle, HANDLE};

/// Closes the handle when dropped.
pub struct OwnedHandle(HANDLE);

impl OwnedHandle {
    /// Takes ownership of `handle`.
    ///
    /// # Safety
    /// `handle` must come from a successful Win32 call, be open, and be owned by no one else,
    /// as it is closed on drop.
    pub unsafe fn from_raw(handle: HANDLE) -> Self {
        Self(handle)
    }

    /// The handle, for Win32 calls; it stays owned by `self`.
    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: `from_raw` guarantees an open handle owned by `self`, closed exactly once.
        if let Err(error) = unsafe { CloseHandle(self.0) } {
            log::debug!("CloseHandle fehlgeschlagen: {error}");
        }
    }
}
