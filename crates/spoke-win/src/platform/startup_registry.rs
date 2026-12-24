use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_SZ,
};

/// Starts Spoke with Windows, or stops doing so.
pub fn set(enabled: bool) {
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "Spoke\0".encode_utf16().collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    let val: Vec<u16> = format!("\"{}\"\0", exe.display())
                        .encode_utf16()
                        .collect();
                    let bytes = std::slice::from_raw_parts(
                        val.as_ptr().cast::<u8>(),
                        val.len() * 2,
                    );
                    let _ = RegSetValueExW(hkey, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes));
                }
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            }
            let _ = RegCloseKey(hkey);
        }
    }
}
