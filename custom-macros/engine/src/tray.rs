//! Ícone na área de notificação. Os ícones são desenhados em memória (sem arquivos .ico):
//! verde = perfil ativo, azul = ligado sem perfil, cinza = desligado.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPV5HEADER, BI_BITFIELDS,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO,
    NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW,
    NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON,
};

use crate::util::copy_wide;

const ICON_ID: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Active = 0,
    Idle = 1,
    Off = 2,
}

pub struct Tray {
    hwnd: HWND,
    callback_msg: u32,
    icons: [HICON; 3],
    state: TrayState,
    tip: String,
}

impl Tray {
    pub fn new(hwnd: HWND, callback_msg: u32) -> Self {
        let icons = [
            make_icon((46, 184, 114)),  // verde
            make_icon((74, 140, 235)),  // azul
            make_icon((122, 127, 135)), // cinza
        ];
        let tray = Tray { hwnd, callback_msg, icons, state: TrayState::Idle, tip: "custom-macros".into() };
        tray.add();
        tray
    }

    /// (Re)cria o ícone. Também é chamado quando o Explorer reinicia.
    pub fn add(&self) {
        let mut d = self.base();
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = self.callback_msg;
        d.hIcon = self.icons[self.state as usize];
        copy_wide(&mut d.szTip, &self.tip);
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &d);
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }

    pub fn update(&mut self, state: TrayState, tip: &str) {
        if state == self.state && tip == self.tip {
            return;
        }
        self.state = state;
        self.tip = tip.to_string();
        let mut d = self.base();
        d.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.hIcon = self.icons[state as usize];
        copy_wide(&mut d.szTip, tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn balloon(&self, title: &str, text: &str, warning: bool) {
        let mut d = self.base();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        copy_wide(&mut d.szInfoTitle, title);
        copy_wide(&mut d.szInfo, text);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    fn base(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = ICON_ID;
        d
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let d = self.base();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
            for icon in self.icons {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
        }
    }
}

/// Círculo colorido com um ponto branco no centro, com bordas suavizadas.
fn make_icon((r, g, b): (u8, u8, u8)) -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).max(16);
        let mut header: BITMAPV5HEADER = zeroed();
        header.bV5Size = size_of::<BITMAPV5HEADER>() as u32;
        header.bV5Width = size;
        header.bV5Height = -size; // de cima para baixo
        header.bV5Planes = 1;
        header.bV5BitCount = 32;
        header.bV5Compression = BI_BITFIELDS;
        header.bV5RedMask = 0x00FF_0000;
        header.bV5GreenMask = 0x0000_FF00;
        header.bV5BlueMask = 0x0000_00FF;
        header.bV5AlphaMask = 0xFF00_0000;

        let mut bits: *mut core::ffi::c_void = null_mut();
        let color = CreateDIBSection(
            null_mut(),
            &header as *const _ as *const BITMAPINFO,
            DIB_RGB_COLORS,
            &mut bits,
            null_mut(),
            0,
        );
        if color.is_null() || bits.is_null() {
            return null_mut();
        }

        let n = size as usize;
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, n * n);
        let c = size as f32 / 2.0;
        let r_outer = c - 0.5;
        let r_dot = size as f32 * 0.2;
        for y in 0..n {
            for x in 0..n {
                let dx = x as f32 + 0.5 - c;
                let dy = y as f32 + 0.5 - c;
                let d = (dx * dx + dy * dy).sqrt();
                let alpha = (r_outer - d + 0.5).clamp(0.0, 1.0);
                let white = (r_dot - d + 0.5).clamp(0.0, 1.0);
                let mix = |ch: u8| (ch as f32 + (255.0 - ch as f32) * white) as u32;
                let a = (alpha * 255.0) as u32;
                pixels[y * n + x] = (a << 24) | (mix(r) << 16) | (mix(g) << 8) | mix(b);
            }
        }

        let mask_bytes = vec![0u8; n.div_ceil(16) * 2 * n];
        let mask = CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as *const _);
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color as _);
        DeleteObject(mask as _);
        icon
    }
}
