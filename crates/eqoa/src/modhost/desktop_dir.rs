//! The player's Desktop folder, as the system names it (Windows: the known folder; elsewhere `~/Desktop`).
use std::path::PathBuf;

/// The Desktop folder, if there is one.
pub(crate) fn desktop_dir() -> Option<PathBuf> {
    desktop_dir_os()
}

#[cfg(windows)]
fn desktop_dir_os() -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    unsafe {
        let shell32 =
            windows_sys::Win32::System::LibraryLoader::LoadLibraryA(b"shell32.dll\0".as_ptr());
        if !shell32.is_null() {
            let proc = windows_sys::Win32::System::LibraryLoader::GetProcAddress(
                shell32,
                b"SHGetKnownFolderPath\0".as_ptr(),
            );
            if let Some(func) = proc {
                type SHGetKnownFolderPathFn = unsafe extern "system" fn(
                    *const windows_sys::core::GUID,
                    u32,
                    windows_sys::Win32::Foundation::HANDLE,
                    *mut *mut u16,
                ) -> i32;
                let sh_get_known_folder_path: SHGetKnownFolderPathFn = std::mem::transmute(func);

                // FOLDERID_Desktop: {B4BFCC3A-DB2C-424C-B029-7FE99A87C641}
                let folder_id = windows_sys::core::GUID {
                    data1: 0xB4BFCC3A,
                    data2: 0xDB2C,
                    data3: 0x424C,
                    data4: [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
                };
                let mut path_ptr: *mut u16 = std::ptr::null_mut();
                if sh_get_known_folder_path(&folder_id, 0, std::ptr::null_mut(), &mut path_ptr) == 0
                    && !path_ptr.is_null()
                {
                    let mut len = 0;
                    while *path_ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(path_ptr, len);
                    let os_str = std::ffi::OsString::from_wide(slice);
                    windows_sys::Win32::System::Com::CoTaskMemFree(path_ptr as *mut c_void);
                    windows_sys::Win32::Foundation::FreeLibrary(shell32);
                    let path = PathBuf::from(os_str);
                    if path.exists() {
                        return Some(path);
                    }
                }
            }
            windows_sys::Win32::Foundation::FreeLibrary(shell32);
        }
    }

    // Fallbacks on Windows
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        let one_drive_desktop = PathBuf::from(&userprofile).join("OneDrive").join("Desktop");
        if one_drive_desktop.exists() {
            return Some(one_drive_desktop);
        }
        let std_desktop = PathBuf::from(&userprofile).join("Desktop");
        if std_desktop.exists() {
            return Some(std_desktop);
        }
    }
    None
}

#[cfg(not(windows))]
fn desktop_dir_os() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home).join("Desktop");
        if p.exists() {
            return Some(p);
        }
    }
    None
}
