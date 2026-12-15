//! Hooks de baixo nível (teclado e mouse) e evento de troca de foco.
//! Os callbacks só traduzem o evento e chamam a lógica em `app`. Nada aqui pode demorar,
//! senão o Windows remove o hook sem avisar.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_F11, VK_F12, VK_MENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, EVENT_SYSTEM_FOREGROUND, HC_ACTION,
    HHOOK, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use macro_core::input::{Input, MouseButton};

use crate::app;
use crate::executor::INJECTED_TAG;
use crate::picker;

/// Hooks instalados; removidos ao sair de escopo.
pub struct Hooks {
    keyboard: HHOOK,
    mouse: HHOOK,
    foreground: HWINEVENTHOOK,
}

pub fn install() -> Result<Hooks, String> {
    unsafe {
        let hmod = GetModuleHandleW(null());
        let hooks = Hooks {
            keyboard: SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0),
            mouse: SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0),
            foreground: SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(foreground_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            ),
        };
        if hooks.keyboard.is_null() || hooks.mouse.is_null() || hooks.foreground.is_null() {
            return Err("não foi possível instalar os hooks de entrada".into());
        }
        Ok(hooks)
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            if !self.keyboard.is_null() {
                UnhookWindowsHookEx(self.keyboard);
            }
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
            }
            if !self.foreground.is_null() {
                UnhookWinEvent(self.foreground);
            }
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam as *const KBDLLHOOKSTRUCT);
        if info.dwExtraInfo != INJECTED_TAG {
            let msg = wparam as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let vk = info.vkCode as u16;
            // Captura de posição pedida pelo editor (Ctrl+Alt+F11 confirma, Esc cancela).
            if picker::is_active() && down {
                if vk == VK_F11 && is_held(VK_CONTROL) && is_held(VK_MENU) {
                    picker::pick_at_cursor(vk);
                    return 1;
                }
                if vk == VK_ESCAPE {
                    picker::cancel_by_user(vk);
                    return 1;
                }
            }
            if up && picker::take_swallow(vk) {
                return 1;
            }
            if down && vk == VK_F12 && is_held(VK_CONTROL) && is_held(VK_MENU) {
                app::toggle_enabled_hotkey();
                return 1;
            }
            if (down || up) && app::handle_input(Input::Key(vk), down) {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        if info.dwExtraInfo != INJECTED_TAG {
            // Movimento e roda não entram em `match` e passam direto.
            let event = match wparam as u32 {
                WM_LBUTTONDOWN => Some((MouseButton::Left, true)),
                WM_LBUTTONUP => Some((MouseButton::Left, false)),
                WM_RBUTTONDOWN => Some((MouseButton::Right, true)),
                WM_RBUTTONUP => Some((MouseButton::Right, false)),
                WM_MBUTTONDOWN => Some((MouseButton::Middle, true)),
                WM_MBUTTONUP => Some((MouseButton::Middle, false)),
                m @ (WM_XBUTTONDOWN | WM_XBUTTONUP) => {
                    let down = m == WM_XBUTTONDOWN;
                    match (info.mouseData >> 16) & 0xFFFF {
                        1 => Some((MouseButton::X1, down)),
                        2 => Some((MouseButton::X2, down)),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some((button, down)) = event {
                if app::handle_input(Input::Mouse(button), down) {
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    app::on_foreground(hwnd);
}

fn is_held(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}
