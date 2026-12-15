//! Entradas (teclas e botões do mouse) e conversão a partir dos nomes usados nos perfis.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    /// Lateral de trás (XBUTTON1).
    X1,
    /// Lateral da frente (XBUTTON2).
    X2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    /// Código de tecla virtual (VK_*).
    Key(u16),
    Mouse(MouseButton),
}

impl Input {
    pub fn parse(name: &str) -> Option<Input> {
        let n = name.trim().to_ascii_lowercase();
        let mouse = match n.as_str() {
            "mouse_left" | "mouse1" => Some(MouseButton::Left),
            "mouse_right" | "mouse2" => Some(MouseButton::Right),
            "mouse_middle" | "mouse3" => Some(MouseButton::Middle),
            "mouse_x1" | "mouse4" => Some(MouseButton::X1),
            "mouse_x2" | "mouse5" => Some(MouseButton::X2),
            _ => None,
        };
        match mouse {
            Some(b) => Some(Input::Mouse(b)),
            None => vk_from_name(&n).map(Input::Key),
        }
    }
}

fn vk_from_name(n: &str) -> Option<u16> {
    let bytes = n.as_bytes();
    if bytes.len() == 1 {
        let c = bytes[0];
        if c.is_ascii_lowercase() {
            return Some(c.to_ascii_uppercase() as u16); // VK_A..VK_Z = 'A'..'Z'
        }
        if c.is_ascii_digit() {
            return Some(c as u16); // VK_0..VK_9 = '0'..'9'
        }
    }
    if let Some(i) = n.strip_prefix('f').and_then(|s| s.parse::<u16>().ok()) {
        if (1..=24).contains(&i) {
            return Some(VK_F1 + i - 1);
        }
    }
    if let Some(d) = n.strip_prefix("num").and_then(|s| s.parse::<u16>().ok()) {
        if d <= 9 {
            return Some(VK_NUMPAD0 + d);
        }
    }
    let vk = match n {
        "space" => VK_SPACE,
        "enter" | "return" => VK_RETURN,
        "esc" | "escape" => VK_ESCAPE,
        "tab" => VK_TAB,
        "backspace" => VK_BACK,
        "shift" | "lshift" => VK_LSHIFT,
        "rshift" => VK_RSHIFT,
        "ctrl" | "lctrl" => VK_LCONTROL,
        "rctrl" => VK_RCONTROL,
        "alt" | "lalt" => VK_LMENU,
        "ralt" => VK_RMENU,
        "capslock" => VK_CAPITAL,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "insert" => VK_INSERT,
        "delete" | "del" => VK_DELETE,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        _ => return None,
    };
    Some(vk)
}
