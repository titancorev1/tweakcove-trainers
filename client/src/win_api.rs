//! Hardened Win32 FFI helpers for Win10 / Win11 compatibility:
//!   - Registry & WebView2 detection (+ Yes/No installer prompt)
//!   - Single-instance mutex & reliable hidden-tray window wakeup
//!   - Monitor work-area logical sizing (safe on 1366x768@125% & 1080p@150%)
//!   - Modern Explorer Folder Picker (IFileOpenDialog FOS_PICKFOLDERS + SHBrowse fallback)
//!   - Resilient WinHTTP (TLS 1.2/1.3, automatic-proxy -> no-proxy fallback, progress callback)
//!   - Live Steam process command-line inspection via NtQueryInformationProcess(60)
//!   - Authenticode verification & on-demand System Tray icon

use std::ffi::{c_void, OsStr};
use std::fs::File;
use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HMODULE, HWND, INVALID_HANDLE_VALUE,
    LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, MultiByteToWideChar, CP_ACP};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, URL_COMPONENTS,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, REG_EXPAND_SZ, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, ShellExecuteW, Shell_NotifyIconW,
    BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, NIF_ICON, NIF_INFO, NIF_MESSAGE,
    NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow, ShowWindow,
    SystemParametersInfoW, TrackPopupMenu, TranslateMessage, HICON, ICONINFO, IDYES, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MB_YESNO, MF_SEPARATOR, MF_STRING, MSG, SPI_GETWORKAREA, SW_HIDE,
    SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSEXW,
    WS_OVERLAPPEDWINDOW,
};

pub const HKCU: HKEY = HKEY_CURRENT_USER;
pub const HKLM: HKEY = HKEY_LOCAL_MACHINE;
pub const MAIN_WINDOW_TITLE: &str = "TweakCove";
pub const SINGLE_INSTANCE_MUTEX: &str = "Local\\TweakCove_SingleInstance_v1";

const WM_TRAY_CALLBACK: u32 = WM_APP + 21;
const WM_TRAY_QUIT: u32 = WM_APP + 22;

static G_TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static G_TRAY_CALLBACK: OnceLock<Mutex<Option<Arc<dyn Fn(TrayCmd) + Send + Sync>>>> =
    OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    ShowWindow,
    QuitApp,
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Detect whether the Windows user interface language is Chinese (CN/TW/HK/SG).
/// Uses standard static read-only kernel32 API to stay completely AV-clean.
pub fn detect_system_lang_is_zh() -> bool {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    (lang_id & 0x03FF) == 0x04 // LANG_CHINESE
}

pub fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    std::ffi::OsString::from_wide(&buf[..end])
        .to_string_lossy()
        .into_owned()
}

pub fn decode_text_auto(bytes: &[u8]) -> String {
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(slice) {
        return s.to_string();
    }
    if slice.is_empty() {
        return String::new();
    }
    for cp in [936u32, CP_ACP] {
        unsafe {
            let needed = MultiByteToWideChar(
                cp,
                0,
                slice.as_ptr(),
                slice.len() as i32,
                null_mut(),
                0,
            );
            if needed > 0 {
                let mut wide = vec![0u16; needed as usize];
                let written = MultiByteToWideChar(
                    cp,
                    0,
                    slice.as_ptr(),
                    slice.len() as i32,
                    wide.as_mut_ptr(),
                    needed,
                );
                if written > 0 {
                    return String::from_utf16_lossy(&wide[..written as usize]);
                }
            }
        }
    }
    String::from_utf8_lossy(slice).into_owned()
}

/// Primary monitor logical work area (excluding taskbar, DPI-normalized).
pub fn get_primary_work_area_logical() -> (f64, f64) {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut _ as *mut c_void, 0) != 0 {
            let dpi = GetDpiForSystem().max(96) as f64;
            let scale = dpi / 96.0;
            let w = ((rc.right - rc.left) as f64 / scale).max(800.0);
            let h = ((rc.bottom - rc.top) as f64 / scale).max(540.0);
            return (w, h);
        }
    }
    (1280.0, 720.0)
}

pub fn reg_read_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    unsafe {
        let mut hkey: HKEY = null_mut();
        let sub_w = to_wide(subkey);
        if RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return None;
        }
        let val_w = to_wide(value_name);
        let mut reg_type = 0u32;
        let mut size = 0u32;
        let rc = RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null_mut(),
            &mut reg_type,
            null_mut(),
            &mut size,
        );
        if rc != 0 || size == 0 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
            RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (size as usize + 1) / 2];
        let rc2 = RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if rc2 != 0 {
            return None;
        }
        let s = from_wide_slice(&buf);
        if s.is_empty() { None } else { Some(s) }
    }
}

pub fn reg_enum_string_values(root: HKEY, subkey: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let mut hkey: HKEY = null_mut();
        let sub_w = to_wide(subkey);
        if RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return out;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = vec![0u16; 260];
            let mut name_len = name_buf.len() as u32;
            let mut reg_type = 0u32;
            let mut data_buf = vec![0u8; 2048];
            let mut data_len = data_buf.len() as u32;
            let rc = RegEnumValueW(
                hkey,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                &mut reg_type,
                data_buf.as_mut_ptr(),
                &mut data_len,
            );
            if rc != 0 {
                break;
            }
            if reg_type == REG_SZ || reg_type == REG_EXPAND_SZ {
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let wlen = (data_len as usize) / 2;
                let mut wslice = Vec::with_capacity(wlen);
                for i in 0..wlen {
                    wslice.push(u16::from_le_bytes([data_buf[i * 2], data_buf[i * 2 + 1]]));
                }
                let val = from_wide_slice(&wslice);
                out.push((name, val));
            }
            idx += 1;
        }
        RegCloseKey(hkey);
    }
    out
}

pub fn is_webview2_installed() -> bool {
    const GUID_STR: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    for (root, key) in [
        (HKLM, format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{}", GUID_STR)),
        (HKLM, format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{}", GUID_STR)),
        (HKCU, format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{}", GUID_STR)),
    ] {
        if let Some(ver) = reg_read_string(root, &key, "pv") {
            let v = ver.trim();
            if !v.is_empty() && v != "0.0.0.0" {
                return true;
            }
        }
    }
    false
}

pub fn show_error_dialog(title: &str, body: &str) {
    unsafe {
        let t = to_wide(title);
        let b = to_wide(body);
        MessageBoxW(null_mut(), b.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

pub fn show_yes_no_dialog(title: &str, body: &str) -> bool {
    unsafe {
        let t = to_wide(title);
        let b = to_wide(body);
        MessageBoxW(null_mut(), b.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONINFORMATION) == IDYES
    }
}

pub struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn try_acquire_single_instance() -> Option<SingleInstanceGuard> {
    let name_w = to_wide(SINGLE_INSTANCE_MUTEX);
    unsafe {
        let h = CreateMutexW(null(), 1, name_w.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(SingleInstanceGuard(h))
    }
}

pub fn bring_existing_window_to_front() {
    let title_w = to_wide(MAIN_WINDOW_TITLE);
    unsafe {
        let hwnd = FindWindowW(null(), title_w.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn hide_window_by_hwnd(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            ShowWindow(hwnd as HWND, SW_HIDE);
        }
    }
}

pub fn show_window_by_hwnd(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            ShowWindow(hwnd as HWND, SW_SHOW);
            ShowWindow(hwnd as HWND, SW_RESTORE);
            SetForegroundWindow(hwnd as HWND);
        }
    }
}

pub fn open_target(target: &str) -> bool {
    let op = to_wide("open");
    let file = to_wide(target);
    unsafe {
        let res = ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
        (res as isize) > 32
    }
}

pub fn launch_exe_with_arg(exe_path: &Path, arg: &str) -> bool {
    let op = to_wide("open");
    let file = to_wide(&exe_path.to_string_lossy());
    let params = to_wide(arg);
    unsafe {
        let res = ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        );
        (res as isize) > 32
    }
}

// =========================================================================
// Modern Windows 10/11 Explorer Folder Picker (IFileOpenDialog FOS_PICKFOLDERS)
// Supports pasting folder paths directly; falls back cleanly to SHBrowseForFolderW.
// =========================================================================

const CLSID_FILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xDC1C5A9C,
    data2: 0xE88A,
    data3: 0x4DDE,
    data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
};
const IID_IFILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xD57C7288,
    data2: 0xD4AD,
    data3: 0x4768,
    data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
};

unsafe fn pick_folder_modern(hwnd: HWND, title: &str) -> Result<Option<String>, ()> {
    let hr_init = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    let need_uninit = hr_init == 0 || hr_init == 1; // S_OK or S_FALSE

    let mut dlg_ptr: *mut c_void = null_mut();
    let hr = CoCreateInstance(
        &CLSID_FILE_OPEN_DIALOG,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_IFILE_OPEN_DIALOG,
        &mut dlg_ptr,
    );
    if hr < 0 || dlg_ptr.is_null() {
        if need_uninit {
            CoUninitialize();
        }
        return Err(());
    }

    // IFileOpenDialog inherits IFileDialog -> IModalWindow -> IUnknown
    // vtable indices: 2=Release, 3=Show, 9=SetOptions, 10=GetOptions, 17=SetTitle, 20=GetResult
    let vtbl = *(dlg_ptr as *const *const *const c_void);
    let release_fn: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
    let show_fn: unsafe extern "system" fn(*mut c_void, HWND) -> i32 = std::mem::transmute(*vtbl.add(3));
    let set_opts_fn: unsafe extern "system" fn(*mut c_void, u32) -> i32 = std::mem::transmute(*vtbl.add(9));
    let get_opts_fn: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 = std::mem::transmute(*vtbl.add(10));
    let set_title_fn: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 = std::mem::transmute(*vtbl.add(17));
    let get_result_fn: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(*vtbl.add(20));

    let mut opts = 0u32;
    let _ = get_opts_fn(dlg_ptr, &mut opts);
    // FOS_PICKFOLDERS (0x20) | FOS_FORCEFILESYSTEM (0x40) | FOS_PATHMUSTEXIST (0x800)
    let _ = set_opts_fn(dlg_ptr, opts | 0x20 | 0x40 | 0x800);

    let title_w = to_wide(title);
    let _ = set_title_fn(dlg_ptr, title_w.as_ptr());

    let mut picked = None;
    if show_fn(dlg_ptr, hwnd) >= 0 {
        let mut item_ptr: *mut c_void = null_mut();
        if get_result_fn(dlg_ptr, &mut item_ptr) >= 0 && !item_ptr.is_null() {
            // IShellItem vtable: 2=Release, 5=GetDisplayName(SIGDN_FILESYSPATH = 0x80058000)
            let item_vtbl = *(item_ptr as *const *const *const c_void);
            let item_release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*item_vtbl.add(2));
            let get_display: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u16) -> i32 =
                std::mem::transmute(*item_vtbl.add(5));

            let mut path_ptr: *mut u16 = null_mut();
            if get_display(item_ptr, 0x8005_8000, &mut path_ptr) >= 0 && !path_ptr.is_null() {
                let mut len = 0usize;
                while *path_ptr.add(len) != 0 && len < 32768 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
                CoTaskMemFree(path_ptr as *const c_void);
                if !s.is_empty() {
                    picked = Some(s);
                }
            }
            item_release(item_ptr);
        }
    }

    release_fn(dlg_ptr);
    if need_uninit {
        CoUninitialize();
    }
    Ok(picked)
}

pub fn pick_folder_dialog(hwnd: HWND, title: &str) -> Option<String> {
    if let Ok(res) = unsafe { pick_folder_modern(hwnd, title) } {
        return res;
    }
    // Fallback for extreme legacy shells
    unsafe {
        let title_w = to_wide(title);
        let mut bi: BROWSEINFOW = std::mem::zeroed();
        bi.hwndOwner = hwnd;
        bi.lpszTitle = title_w.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
        CoTaskMemFree(pidl as *const c_void);
        if ok != 0 {
            let s = from_wide_slice(&buf);
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

// =========================================================================
// Process Checks & Live Steam Command-Line Reader (NtQueryInformationProcess)
// =========================================================================

pub fn is_process_running(process_name: &str) -> bool {
    let target = process_name.trim();
    if target.is_empty() {
        return false;
    }
    let clean = Path::new(target)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(target);
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let exe_name = from_wide_slice(&pe.szExeFile);
                if exe_name.eq_ignore_ascii_case(clean) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

type FnNtQueryInformationProcess = unsafe extern "system" fn(
    HANDLE,
    u32,
    *mut c_void,
    u32,
    *mut u32,
) -> i32;

fn query_process_command_line(hproc: HANDLE) -> Option<String> {
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
    let ntdll = to_wide("ntdll.dll");
    unsafe {
        let hmod: HMODULE = GetModuleHandleW(ntdll.as_ptr());
        if hmod.is_null() {
            return None;
        }
        let proc_ptr = GetProcAddress(hmod, b"NtQueryInformationProcess\0".as_ptr())?;
        let nt_query: FnNtQueryInformationProcess = std::mem::transmute(proc_ptr);

        let mut needed: u32 = 0;
        let _ = nt_query(hproc, PROCESS_COMMAND_LINE_INFORMATION, null_mut(), 0, &mut needed);
        if needed < std::mem::size_of::<UnicodeString>() as u32 || needed > 65536 {
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        let status = nt_query(
            hproc,
            PROCESS_COMMAND_LINE_INFORMATION,
            buf.as_mut_ptr() as *mut c_void,
            needed,
            &mut needed,
        );
        if status < 0 {
            return None;
        }
        let us = &*(buf.as_ptr() as *const UnicodeString);
        if us.length == 0 || us.buffer.is_null() {
            return None;
        }
        let buf_start = buf.as_ptr() as usize;
        let buf_end = buf_start + buf.len();
        let str_start = us.buffer as usize;
        let str_bytes = us.length as usize;
        if str_start < buf_start || str_start.saturating_add(str_bytes) > buf_end {
            return None;
        }
        let slice = std::slice::from_raw_parts(us.buffer, str_bytes / 2);
        Some(String::from_utf16_lossy(slice))
    }
}

/// Inspect running `steam.exe` and `steamwebhelper.exe` command lines without spawning any child process.
pub fn list_steam_process_cmdlines() -> Vec<(String, String)> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return out;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let exe_name = from_wide_slice(&pe.szExeFile);
                if exe_name.eq_ignore_ascii_case("steam.exe")
                    || exe_name.eq_ignore_ascii_case("steamwebhelper.exe")
                {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pe.th32ProcessID);
                    if !h.is_null() {
                        if let Some(cmd) = query_process_command_line(h) {
                            out.push((exe_name, cmd));
                        }
                        CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

pub fn is_authenticode_trusted(path: &Path) -> bool {
    let path_w = to_wide(&path.to_string_lossy());
    unsafe {
        let mut file_info: WINTRUST_FILE_INFO = std::mem::zeroed();
        file_info.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        file_info.pcwszFilePath = path_w.as_ptr();

        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file_info };
        data.dwStateAction = WTD_STATEACTION_VERIFY;

        let mut guid = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let rc = WinVerifyTrust(null_mut(), &mut guid, &mut data as *mut _ as *mut _);

        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(null_mut(), &mut guid, &mut data as *mut _ as *mut _);

        rc == 0
    }
}

// =========================================================================
// Hardened Native WinHTTP Client (TLS 1.2/1.3 + Proxy Fallback + Progress)
// =========================================================================

struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
    is_https: bool,
}

fn crack_url(url: &str) -> Result<ParsedUrl, String> {
    let wide = to_wide(url);
    unsafe {
        let mut host_buf = vec![0u16; 256];
        let mut path_buf = vec![0u16; 2048];
        let mut extra_buf = vec![0u16; 2048];
        let mut comps: URL_COMPONENTS = std::mem::zeroed();
        comps.dwStructSize = std::mem::size_of::<URL_COMPONENTS>() as u32;
        comps.lpszHostName = host_buf.as_mut_ptr();
        comps.dwHostNameLength = host_buf.len() as u32;
        comps.lpszUrlPath = path_buf.as_mut_ptr();
        comps.dwUrlPathLength = path_buf.len() as u32;
        comps.lpszExtraInfo = extra_buf.as_mut_ptr();
        comps.dwExtraInfoLength = extra_buf.len() as u32;

        if WinHttpCrackUrl(wide.as_ptr(), 0, 0, &mut comps) == 0 {
            return Err("URL 格式无效".to_string());
        }
        let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
        let path = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
        let extra = String::from_utf16_lossy(&extra_buf[..comps.dwExtraInfoLength as usize]);
        let full_path = if path.is_empty() {
            format!("/{}", extra)
        } else {
            format!("{}{}", path, extra)
        };
        Ok(ParsedUrl {
            host,
            port: comps.nPort,
            path_and_query: full_path,
            is_https: comps.nScheme == 2,
        })
    }
}

unsafe fn open_winhttp_session(access_type: u32, timeout_ms: i32) -> *mut c_void {
    let ua = to_wide("TweakCove/1.0");
    let h = WinHttpOpen(ua.as_ptr(), access_type, null(), null(), 0);
    if h.is_null() {
        return null_mut();
    }
    WinHttpSetTimeouts(h, 10_000, 10_000, timeout_ms, timeout_ms);
    // Explicitly enable TLS 1.2 (0x0800) + TLS 1.3 (0x2000), falling back to TLS 1.2 on older Win10
    let tls12_13: u32 = 0x0000_0800 | 0x0000_2000;
    if WinHttpSetOption(
        h,
        WINHTTP_OPTION_SECURE_PROTOCOLS,
        &tls12_13 as *const u32 as *const _,
        std::mem::size_of::<u32>() as u32,
    ) == 0
    {
        let tls12: u32 = 0x0000_0800;
        let _ = WinHttpSetOption(
            h,
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            &tls12 as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
    h
}

fn http_request_with_access(
    access_type: u32,
    method: &str,
    parsed: &ParsedUrl,
    json_body: Option<&[u8]>,
    timeout_ms: i32,
) -> Result<(u32, Vec<u8>), String> {
    unsafe {
        let h_session = open_winhttp_session(access_type, timeout_ms);
        if h_session.is_null() {
            return Err("初始化网络会话失败".to_string());
        }
        let host_w = to_wide(&parsed.host);
        let h_connect = WinHttpConnect(h_session, host_w.as_ptr(), parsed.port, 0);
        if h_connect.is_null() {
            WinHttpCloseHandle(h_session);
            return Err("连接服务器失败".to_string());
        }
        let method_w = to_wide(method);
        let path_w = to_wide(&parsed.path_and_query);
        let flags = if parsed.is_https { WINHTTP_FLAG_SECURE } else { 0 };
        let h_req = WinHttpOpenRequest(
            h_connect,
            method_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        );
        if h_req.is_null() {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err("创建网络请求失败".to_string());
        }
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        WinHttpSetOption(
            h_req,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &policy as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        let headers_w = json_body.map(|_| to_wide("Content-Type: application/json; charset=utf-8\r\n"));
        let (hdr_ptr, hdr_len) = match &headers_w {
            Some(h) => (h.as_ptr(), (h.len() - 1) as u32),
            None => (null(), 0),
        };
        let (body_ptr, body_len) = match json_body {
            Some(b) => (b.as_ptr() as *const _, b.len() as u32),
            None => (null(), 0),
        };

        let sent = WinHttpSendRequest(h_req, hdr_ptr, hdr_len, body_ptr, body_len, body_len, 0);
        if sent == 0 || WinHttpReceiveResponse(h_req, null_mut()) == 0 {
            let err = GetLastError();
            WinHttpCloseHandle(h_req);
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err(format!("网络请求失败 (code={})", err));
        }

        let mut status_code = 0u32;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut _,
            &mut status_size,
            null_mut(),
        );

        let mut out = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail) == 0 || avail == 0 {
                break;
            }
            let mut chunk = vec![0u8; avail as usize];
            let mut read = 0u32;
            if WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut _, avail, &mut read) == 0
                || read == 0
            {
                break;
            }
            out.extend_from_slice(&chunk[..read as usize]);
        }

        WinHttpCloseHandle(h_req);
        WinHttpCloseHandle(h_connect);
        WinHttpCloseHandle(h_session);
        Ok((status_code, out))
    }
}

pub fn http_request(
    method: &str,
    url: &str,
    json_body: Option<&[u8]>,
    timeout_ms: i32,
) -> Result<(u32, Vec<u8>), String> {
    let parsed = crack_url(url)?;
    match http_request_with_access(
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        method,
        &parsed,
        json_body,
        timeout_ms,
    ) {
        Ok(res) => Ok(res),
        Err(_) => http_request_with_access(
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            method,
            &parsed,
            json_body,
            timeout_ms,
        ),
    }
}

fn http_download_with_access<F: FnMut(u8)>(
    access_type: u32,
    parsed: &ParsedUrl,
    dest: &Path,
    expected_size: u64,
    timeout_ms: i32,
    on_progress: &mut F,
) -> Result<u64, String> {
    unsafe {
        let h_session = open_winhttp_session(access_type, timeout_ms);
        if h_session.is_null() {
            return Err("初始化下载会话失败".to_string());
        }
        let host_w = to_wide(&parsed.host);
        let h_connect = WinHttpConnect(h_session, host_w.as_ptr(), parsed.port, 0);
        if h_connect.is_null() {
            WinHttpCloseHandle(h_session);
            return Err("连接下载源失败".to_string());
        }
        let get_w = to_wide("GET");
        let path_w = to_wide(&parsed.path_and_query);
        let flags = if parsed.is_https { WINHTTP_FLAG_SECURE } else { 0 };
        let h_req = WinHttpOpenRequest(
            h_connect,
            get_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        );
        if h_req.is_null() {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err("创建下载请求失败".to_string());
        }
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        WinHttpSetOption(
            h_req,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &policy as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        if WinHttpSendRequest(h_req, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(h_req, null_mut()) == 0
        {
            let err = GetLastError();
            WinHttpCloseHandle(h_req);
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err(format!("下载请求失败 (code={})", err));
        }

        let mut status_code = 0u32;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut _,
            &mut status_size,
            null_mut(),
        );
        if status_code < 200 || status_code >= 300 {
            WinHttpCloseHandle(h_req);
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err(format!("下载源返回 HTTP {}", status_code));
        }

        let mut clen_buf = vec![0u16; 64];
        let mut clen_bytes = (clen_buf.len() * 2) as u32;
        let header_len = if WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_CONTENT_LENGTH,
            null(),
            clen_buf.as_mut_ptr() as *mut _,
            &mut clen_bytes,
            null_mut(),
        ) != 0
        {
            from_wide_slice(&clen_buf).trim().parse::<u64>().unwrap_or(0)
        } else {
            0
        };
        let total_expected = if header_len > 0 { header_len } else { expected_size };

        let mut file = File::create(dest).map_err(|e| format!("创建本地文件失败: {}", e))?;
        let mut downloaded = 0u64;
        let mut last_pct: u8 = 0;
        let mut buf = vec![0u8; 65536];
        on_progress(1);

        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail) == 0 || avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            if WinHttpReadData(h_req, buf.as_mut_ptr() as *mut _, want, &mut read) == 0
                || read == 0
            {
                break;
            }
            file.write_all(&buf[..read as usize])
                .map_err(|e| format!("写入文件失败: {}", e))?;
            downloaded += read as u64;
            if total_expected > 0 {
                let pct = ((downloaded.saturating_mul(90)) / total_expected).clamp(1, 90) as u8;
                if pct >= last_pct + 2 || pct == 90 {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }

        WinHttpCloseHandle(h_req);
        WinHttpCloseHandle(h_connect);
        WinHttpCloseHandle(h_session);
        Ok(downloaded)
    }
}

pub fn http_download_to_file_with_progress<F: FnMut(u8)>(
    url: &str,
    dest: &Path,
    expected_size: u64,
    timeout_ms: i32,
    mut on_progress: F,
) -> Result<u64, String> {
    let parsed = crack_url(url)?;
    match http_download_with_access(
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        &parsed,
        dest,
        expected_size,
        timeout_ms,
        &mut on_progress,
    ) {
        Ok(n) => Ok(n),
        Err(_) => http_download_with_access(
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            &parsed,
            dest,
            expected_size,
            timeout_ms,
            &mut on_progress,
        ),
    }
}

// =========================================================================
// App Icon & On-Demand System Tray
// =========================================================================

pub fn app_icon_rgba_32() -> Vec<u8> {
    let size = 32usize;
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32;
            let v = (y as f32 + 0.5) / size as f32;
            let dx = (u - 0.5).abs() - 0.30;
            let dy = (v - 0.5).abs() - 0.30;
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0)
                - 0.16;
            let alpha = if dist <= -0.02 {
                1.0
            } else if dist <= 0.02 {
                1.0 - (dist + 0.02) / 0.04
            } else {
                0.0
            };

            let (mut r, mut g, mut b) = (
                14.0 + 10.0 * (1.0 - v),
                17.0 + 13.0 * (1.0 - v),
                24.0 + 18.0 * (1.0 - v),
            );
            let t_bar = v >= 0.27 && v <= 0.37 && u >= 0.25 && u <= 0.75;
            let t_stem = u >= 0.45 && u <= 0.55 && v >= 0.27 && v <= 0.75;
            if t_bar || t_stem {
                r = 242.0;
                g = 244.0;
                b = 248.0;
            }
            let cx = u - 0.62;
            let cy = v - 0.63;
            let rad = (cx * cx + cy * cy).sqrt();
            if rad >= 0.10
                && rad <= 0.175
                && (cx >= -0.02 || cy >= 0.02)
                && !(cx > 0.06 && cy < -0.04)
            {
                r = 52.0;
                g = 211.0;
                b = 153.0;
            }
            let i = (y * size + x) * 4;
            out[i] = r as u8;
            out[i + 1] = g as u8;
            out[i + 2] = b as u8;
            out[i + 3] = (alpha * 255.0) as u8;
        }
    }
    out
}

unsafe fn create_tray_hicon() -> HICON {
    let rgba = app_icon_rgba_32();
    let mut bgra = vec![0u8; 32 * 32 * 4];
    for i in 0..(32 * 32) {
        bgra[i * 4] = rgba[i * 4 + 2];
        bgra[i * 4 + 1] = rgba[i * 4 + 1];
        bgra[i * 4 + 2] = rgba[i * 4];
        bgra[i * 4 + 3] = rgba[i * 4 + 3];
    }
    let hbm_color = CreateBitmap(32, 32, 1, 32, bgra.as_ptr() as *const _);
    let mask = vec![0u8; 32 * 4];
    let hbm_mask = CreateBitmap(32, 32, 1, 1, mask.as_ptr() as *const _);
    let mut ii: ICONINFO = std::mem::zeroed();
    ii.fIcon = 1;
    ii.hbmMask = hbm_mask;
    ii.hbmColor = hbm_color;
    let icon = CreateIconIndirect(&ii);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);
    icon
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                emit_tray_cmd(TrayCmd::ShowWindow);
            } else if ev == WM_RBUTTONUP {
                let menu = CreatePopupMenu();
                if !menu.is_null() {
                    let l_open = to_wide("打开 TweakCove");
                    let l_quit = to_wide("退出守护并关闭");
                    AppendMenuW(menu, MF_STRING, 1001, l_open.as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    AppendMenuW(menu, MF_STRING, 1002, l_quit.as_ptr());
                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    SetForegroundWindow(hwnd);
                    TrackPopupMenu(
                        menu,
                        TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        null(),
                    );
                    DestroyMenu(menu);
                }
            }
            0
        }
        WM_COMMAND => {
            match (wparam & 0xFFFF) as i32 {
                1001 => emit_tray_cmd(TrayCmd::ShowWindow),
                1002 => emit_tray_cmd(TrayCmd::QuitApp),
                _ => {}
            }
            0
        }
        WM_TRAY_QUIT | WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn emit_tray_cmd(cmd: TrayCmd) {
    if let Some(lock) = G_TRAY_CALLBACK.get() {
        if let Ok(guard) = lock.lock() {
            if let Some(cb) = guard.as_ref() {
                cb(cmd);
            }
        }
    }
}

pub fn notify_tray_balloon(title: &str, body: &str, warn: bool) {
    let raw_hwnd = G_TRAY_HWND.load(Ordering::Relaxed);
    if raw_hwnd == 0 {
        return;
    }
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = raw_hwnd as HWND;
        nid.uID = 1;
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = if warn { NIIF_WARNING } else { NIIF_INFO };
        let wt = to_wide(title);
        let tl = wt.len().min(nid.szInfoTitle.len() - 1);
        nid.szInfoTitle[..tl].copy_from_slice(&wt[..tl]);
        let wb = to_wide(body);
        let bl = wb.len().min(nid.szInfo.len() - 1);
        nid.szInfo[..bl].copy_from_slice(&wb[..bl]);
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn start_tray_icon(cb: Arc<dyn Fn(TrayCmd) + Send + Sync>) {
    if G_TRAY_HWND.load(Ordering::Relaxed) != 0 {
        return;
    }
    if let Ok(mut g) = G_TRAY_CALLBACK.get_or_init(|| Mutex::new(None)).lock() {
        *g = Some(cb);
    }
    std::thread::spawn(|| unsafe {
        let class_name = to_wide("TweakCoveTrayWndClass");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wnd_proc),
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide("TweakCoveTray").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        G_TRAY_HWND.store(hwnd as isize, Ordering::Relaxed);

        let icon = create_tray_hicon();
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = icon;
        let tip = to_wide("TweakCove · Steam 安全守护运行中");
        let tlen = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..tlen].copy_from_slice(&tip[..tlen]);
        Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Shell_NotifyIconW(NIM_DELETE, &nid);
        DestroyIcon(icon);
        G_TRAY_HWND.store(0, Ordering::Relaxed);
    });
}

pub fn stop_tray_icon() {
    let raw_hwnd = G_TRAY_HWND.load(Ordering::Relaxed);
    if raw_hwnd != 0 {
        unsafe {
            PostMessageW(raw_hwnd as HWND, WM_TRAY_QUIT, 0, 0);
        }
    }
}
