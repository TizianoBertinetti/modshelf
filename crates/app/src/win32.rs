//! Integración puntual con APIs Win32 (procesos, disco, Explorer y URLs).

use crate::error::AppResult;
use std::path::Path;

/// Indica si Los Sims 4 (`TS4_x64.exe`) está abierto en este momento.
#[cfg(windows)]
pub fn is_game_running() -> bool {
    process_running("TS4_x64.exe")
}

#[cfg(windows)]
fn process_running(exe: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    // SAFETY: llamada estándar a ToolHelp sin punteros persistentes.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return false;
    }

    // SAFETY: `dwSize` se inicializa con el tamaño exacto de `PROCESSENTRY32W`.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

    // SAFETY: `snap` es un handle válido y `entry` tiene `dwSize` válido.
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
    let mut found = false;
    while ok != 0 {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if name.eq_ignore_ascii_case(exe) {
            found = true;
            break;
        }
        // SAFETY: continúa la enumeración sobre el mismo snapshot válido.
        ok = unsafe { Process32NextW(snap, &mut entry) };
    }

    // SAFETY: cierra el snapshot obtenido de `CreateToolhelp32Snapshot`.
    unsafe { CloseHandle(snap) };
    found
}

#[cfg(not(windows))]
pub fn is_game_running() -> bool {
    false
}

/// Abre una URL en el navegador predeterminado mediante `ShellExecuteW`.
#[cfg(windows)]
pub fn shell_open_url(url: &str) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain([0]).collect();
    let target: Vec<u16> = std::ffi::OsStr::new(url).encode_wide().chain([0]).collect();
    // SAFETY: `verb` y `target` terminan en 0 y viven durante la llamada.
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) <= 32 {
        return Err("No se pudo abrir el navegador.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn shell_open_url(_url: &str) -> AppResult<()> {
    Err("Solo disponible en Windows.".into())
}

/// Abre el Explorador de Windows seleccionando una ruta ya canonicalizada dentro de Mods.
#[cfg(windows)]
pub fn reveal_in_explorer(canon: &Path) -> AppResult<()> {
    use std::os::windows::process::CommandExt;

    let s = canon.to_string_lossy();
    let clean = s
        .strip_prefix(r"\\?\UNC\")
        .map(|u| format!(r"\\{u}"))
        .unwrap_or_else(|| s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
    if clean.contains('"') || clean.chars().any(char::is_control) {
        return Err("Ruta no permitida".into());
    }
    std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{clean}\""))
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(_canon: &Path) -> AppResult<()> {
    Err("Solo disponible en Windows.".into())
}

/// Si el disco de `path` es mecánico (Windows informa una "penalidad de búsqueda").
#[cfg(windows)]
pub fn seek_penalty(path: &Path) -> Option<bool> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
        STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
    };

    let s = path.to_string_lossy();
    let drive = s.get(0..2).filter(|d| d.ends_with(':'))?;
    let dev: Vec<u16> = format!("\\\\.\\{drive}").encode_utf16().chain([0]).collect();
    // SAFETY: llamadas a la API de Windows con punteros a variables locales del tamaño indicado.
    unsafe {
        let h = CreateFileW(
            dev.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let q = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut out: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut ret = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            &q as *const _ as *const _,
            std::mem::size_of_val(&q) as u32,
            &mut out as *mut _ as *mut _,
            std::mem::size_of_val(&out) as u32,
            &mut ret,
            std::ptr::null_mut(),
        );
        CloseHandle(h);
        (ok != 0).then_some(out.IncursSeekPenalty != 0)
    }
}

#[cfg(not(windows))]
pub fn seek_penalty(_: &Path) -> Option<bool> {
    None
}

/// Bytes libres disponibles en el volumen de `dir`.
#[cfg(windows)]
pub fn disk_free(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` termina en 0 y `free` vive durante la llamada.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn disk_free(_dir: &Path) -> Option<u64> {
    None
}

/// Número de compilación de Windows (para el diagnóstico), del registro.
#[cfg(windows)]
pub fn windows_build() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let name = wide("CurrentBuildNumber");
    let mut buf = [0u16; 32];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: cadenas terminadas en 0 y `bytes` con el tamaño real de `buf`.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    (status == 0).then(|| String::from_utf16_lossy(&buf[..len]))
}

#[cfg(not(windows))]
pub fn windows_build() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn finds_running_programs_by_name() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_str().unwrap();
        assert!(super::process_running(name));
        assert!(super::process_running(&name.to_uppercase()));
        assert!(!super::process_running("no-existe-modshelf.exe"));
    }
}
