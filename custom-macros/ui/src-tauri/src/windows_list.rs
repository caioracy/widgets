//! Janelas abertas (uma por programa), para o usuário escolher o jogo numa lista
//! em vez de digitar o nome do executável.

use std::collections::HashSet;

use serde::Serialize;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, GW_OWNER, WS_EX_TOOLWINDOW,
};

#[derive(Serialize)]
pub struct OpenWindow {
    pub title: String,
    /// Executável em minúsculas.
    pub process: String,
}

/// Programas do sistema e do próprio custom-macros, que nunca são "o jogo".
const IGNORED: &[&str] = &[
    "explorer.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "lockapp.exe",
    "msedgewebview2.exe",
    "macro-engine.exe",
    "custom-macros-ui.exe",
];

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` é o `&mut Vec<HWND>` passado por `list()` durante o EnumWindows.
    let list = unsafe { &mut *(lparam as *mut Vec<HWND>) };
    list.push(hwnd);
    1
}

pub fn list() -> Vec<OpenWindow> {
    let mut hwnds: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(Some(collect), &mut hwnds as *mut Vec<HWND> as LPARAM);
    }
    let own = unsafe { GetCurrentProcessId() };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for hwnd in hwnds {
        let Some(title) = app_window_title(hwnd) else { continue };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 || pid == own {
            continue;
        }
        let Some(process) = process_name(pid) else { continue };
        if IGNORED.contains(&process.as_str()) || !seen.insert(process.clone()) {
            continue;
        }
        out.push(OpenWindow { title, process });
    }
    out.sort_by_key(|w| w.title.to_lowercase());
    out
}

/// Título de uma janela "de aplicativo" (visível, sem dono, não é ferramenta nem oculta pelo DWM).
fn app_window_title(hwnd: HWND) -> Option<String> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
            return None;
        }
        if (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW != 0 {
            return None;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as _, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 {
            return None;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]).trim().to_string();
        (!title.is_empty()).then_some(title)
    }
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(|s| s.to_ascii_lowercase())
    }
}
