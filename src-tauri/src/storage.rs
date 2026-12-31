use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DriveInfo {
    letter: String,
    label: String,
    filesystem: String,
    kind: String,
    total_bytes: u64,
    free_bytes: u64,
}

#[cfg(windows)]
fn drive_kind(kind: u32) -> &'static str {
    match kind {
        2 => "Removable",
        3 => "Fixed",
        4 => "Network",
        5 => "CD-ROM",
        6 => "RAM",
        _ => "Unknown",
    }
}

#[cfg(windows)]
fn read_drive(drive: &str) -> Option<DriveInfo> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
    };

    let path: Vec<u16> = OsString::from(format!("{drive}\\"))
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let kind = unsafe { GetDriveTypeW(path.as_ptr()) };
    if kind == 0 || kind == 1 {
        return None;
    }

    let mut free_available = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free_available,
            &mut total,
            &mut free,
        )
    } == 0
    {
        return None;
    }

    let mut label = vec![0u16; 261];
    let mut filesystem = vec![0u16; 261];
    let mut serial = 0u32;
    let mut max_component = 0u32;
    let mut flags = 0u32;
    let has_volume = unsafe {
        GetVolumeInformationW(
            path.as_ptr(),
            label.as_mut_ptr(),
            label.len() as u32,
            &mut serial,
            &mut max_component,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };

    let decode = |buffer: &[u16]| {
        let end = buffer.iter().position(|&value| value == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    };

    Some(DriveInfo {
        letter: drive.to_string(),
        label: if has_volume != 0 { decode(&label) } else { String::new() },
        filesystem: if has_volume != 0 { decode(&filesystem) } else { String::new() },
        kind: drive_kind(kind).to_string(),
        total_bytes: total,
        free_bytes: free_available,
    })
}

#[cfg(windows)]
#[tauri::command]
pub async fn get_system_drives() -> Result<Vec<DriveInfo>, String> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;

    let drives = unsafe { GetLogicalDrives() };
    let mut result = Vec::new();
    for index in 0..26 {
        if drives & (1 << index) != 0 {
            let letter = format!("{}:", (b'A' + index) as char);
            if let Some(drive) = read_drive(&letter) {
                result.push(drive);
            }
        }
    }
    Ok(result)
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn get_system_drives() -> Result<Vec<DriveInfo>, String> {
    Ok(Vec::new())
}
