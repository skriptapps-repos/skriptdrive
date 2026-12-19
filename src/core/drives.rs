//! Liste des lecteurs avec espace libre. À appeler hors du thread UI
//! (un lecteur réseau ou amovible peut bloquer).

use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Drive {
    pub root: PathBuf,
    pub free: u64,
    pub total: u64,
}

#[cfg(windows)]
pub fn list_drives() -> Vec<Drive> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetLogicalDrives};
    use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS};

    unsafe {
        // Pas de boîte de dialogue « insérez un disque ».
        SetErrorMode(SEM_FAILCRITICALERRORS);
    }
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i as u8) as char);
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free as *mut u64),
                Some(&mut total as *mut u64),
                Some(&mut total_free as *mut u64),
            )
        }
        .is_ok();
        out.push(Drive { root: PathBuf::from(root), free: if ok { free } else { 0 }, total: if ok { total } else { 0 } });
    }
    out
}

#[cfg(not(windows))]
pub fn list_drives() -> Vec<Drive> {
    vec![Drive { root: PathBuf::from("/"), free: 0, total: 0 }]
}
