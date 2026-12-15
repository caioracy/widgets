//! Thread executora: gera o input (SendInput) e cuida dos tempos.
//! Fica fora dos hooks para que eles respondam ao Windows imediatamente.

use std::collections::HashSet;
use std::mem::size_of;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use macro_core::input::{Input, MouseButton};
use crate::profile::Step;

/// Marca colocada em `dwExtraInfo` de todo input gerado pelo motor ('MCRO'),
/// para os hooks deixarem passar sem processar de novo.
pub const INJECTED_TAG: usize = 0x4D43_524F;

const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x2;
const TIMER_ALL_ACCESS: u32 = 0x1F_0003;
const XBUTTON1: i32 = 0x1;
const XBUTTON2: i32 = 0x2;

pub enum Command {
    Press(Input),
    Release(Input),
    Run(Arc<[Step]>, Duration),
    ReleaseAll,
}

pub fn spawn(enabled: Arc<AtomicBool>, busy: Arc<AtomicBool>) -> (Sender<Command>, JoinHandle<()>) {
    let (tx, rx) = channel();
    let handle = thread::Builder::new()
        .name("executor".into())
        .spawn(move || Executor::new(enabled, busy).run(rx))
        .expect("não foi possível criar a thread executora");
    (tx, handle)
}

struct Executor {
    enabled: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    /// Entradas que o motor está segurando agora.
    held: HashSet<Input>,
    timer: Timer,
}

impl Executor {
    fn new(enabled: Arc<AtomicBool>, busy: Arc<AtomicBool>) -> Self {
        Self { enabled, busy, held: HashSet::new(), timer: Timer::new() }
    }

    fn run(mut self, rx: Receiver<Command>) {
        for cmd in rx {
            match cmd {
                Command::Press(i) => {
                    self.held.insert(i);
                    send(&[event(i, false)]);
                }
                Command::Release(i) => {
                    if self.held.remove(&i) {
                        send(&[event(i, true)]);
                    }
                }
                Command::ReleaseAll => self.release_all(),
                Command::Run(steps, press) => {
                    self.busy.store(true, Ordering::SeqCst);
                    self.run_sequence(&steps, press);
                    self.busy.store(false, Ordering::SeqCst);
                }
            }
        }
        // Canal fechado: o motor está encerrando.
        self.release_all();
    }

    fn run_sequence(&mut self, steps: &[Step], press: Duration) {
        let mut pressed_here = Vec::new();
        for step in steps {
            if !self.enabled.load(Ordering::SeqCst) {
                log!("Sequência interrompida (macros desligadas)");
                break;
            }
            match *step {
                Step::Tap(i) => self.tap(i, press),
                Step::Down(i) => {
                    send(&[event(i, false)]);
                    self.held.insert(i);
                    pressed_here.push(i);
                }
                Step::Up(i) => {
                    self.held.remove(&i);
                    send(&[event(i, true)]);
                }
                Step::Click { button, at } => {
                    if let Some((fx, fy)) = at {
                        if !move_to_window_point(fx, fy) {
                            log!("Sequência cancelada: não consegui localizar a janela em foco");
                            break;
                        }
                        // Dá ao jogo um instante para registrar o cursor antes do clique.
                        self.timer.sleep(press);
                    }
                    self.tap(button, press);
                }
                Step::Wait(d) => self.timer.sleep(d),
            }
        }
        // Nada fica preso depois da sequência.
        for i in pressed_here {
            if self.held.remove(&i) {
                send(&[event(i, true)]);
            }
        }
    }

    fn tap(&self, i: Input, press: Duration) {
        send(&[event(i, false)]);
        self.timer.sleep(press);
        send(&[event(i, true)]);
    }

    fn release_all(&mut self) {
        for i in self.held.drain() {
            send(&[event(i, true)]);
        }
    }
}

// ---------- Geração de input ----------

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
    }
}

fn event(i: Input, up: bool) -> INPUT {
    match i {
        Input::Key(vk) => key_input(vk, up),
        Input::Mouse(b) => mouse_button_input(b, up),
    }
}

/// Teclado por scancode: compatível com jogos que leem DirectInput ou Raw Input.
fn key_input(vk: u16, up: bool) -> INPUT {
    let sc = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_EX) };
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    let mut scan = 0u16;
    if sc != 0 {
        flags |= KEYEVENTF_SCANCODE;
        scan = (sc & 0xFF) as u16;
        if sc & 0xFF00 == 0xE000 {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECTED_TAG },
        },
    }
}

fn mouse_button_input(b: MouseButton, up: bool) -> INPUT {
    let (flags, data) = match (b, up) {
        (MouseButton::Left, false) => (MOUSEEVENTF_LEFTDOWN, 0),
        (MouseButton::Left, true) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::X1, false) => (MOUSEEVENTF_XDOWN, XBUTTON1),
        (MouseButton::X1, true) => (MOUSEEVENTF_XUP, XBUTTON1),
        (MouseButton::X2, false) => (MOUSEEVENTF_XDOWN, XBUTTON2),
        (MouseButton::X2, true) => (MOUSEEVENTF_XUP, XBUTTON2),
    };
    mouse_input(0, 0, data, flags)
}

fn mouse_input(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as _,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: INJECTED_TAG,
            },
        },
    }
}

/// Move o cursor para (fx, fy), em frações da área da janela em foco.
fn move_to_window_point(fx: f64, fy: f64) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut rc: RECT = std::mem::zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        if GetClientRect(hwnd, &mut rc) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
            return false;
        }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 {
            return false;
        }
        let px = origin.x + (fx * (w - 1) as f64).round() as i32;
        let py = origin.y + (fy * (h - 1) as f64).round() as i32;

        // Coordenadas absolutas normalizadas (0..65535) sobre a área de todos os monitores.
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2);
        let nx = ((px - vx) as i64 * 65535 / (vw - 1) as i64) as i32;
        let ny = ((py - vy) as i64 * 65535 / (vh - 1) as i64) as i32;

        send(&[mouse_input(
            nx,
            ny,
            0,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        )]);
        true
    }
}

// ---------- Timer de alta resolução ----------

/// Espera precisa (~0,5 ms) sem ocupar CPU. Se o Windows não oferecer o timer, usa `thread::sleep`.
struct Timer(HANDLE);

impl Timer {
    fn new() -> Self {
        let h = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if h.is_null() {
            log!("Timer de alta resolução indisponível; usando sleep padrão (menos preciso)");
        }
        Timer(h)
    }

    fn sleep(&self, d: Duration) {
        if d.is_zero() {
            return;
        }
        if !self.0.is_null() {
            // Valor negativo = tempo relativo, em unidades de 100 ns.
            let due: i64 = -((d.as_nanos() / 100) as i64).max(1);
            unsafe {
                if SetWaitableTimer(self.0, &due, 0, None, null(), 0) != 0 {
                    WaitForSingleObject(self.0, INFINITE);
                    return;
                }
            }
        }
        thread::sleep(d);
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
