//! "Capturar posição" do editor: o usuário põe o mouse sobre um ponto da janela do jogo
//! e aperta Ctrl+Alt+F11 (Esc cancela). Não usa clique, para o jogo não receber nada.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use macro_core::ipc::PickResult;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClientRect, GetCursorPos, WindowFromPoint, GA_ROOT,
};

use crate::foreground;

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Tecla cujo "soltar" deve ser engolido (a que concluiu ou cancelou a captura).
static SWALLOW_UP: AtomicU32 = AtomicU32::new(0);
static REPLY: Mutex<Option<Sender<Option<PickResult>>>> = Mutex::new(None);

pub fn begin() -> Receiver<Option<PickResult>> {
    let (tx, rx) = channel();
    *REPLY.lock().unwrap() = Some(tx);
    ACTIVE.store(true, Ordering::SeqCst);
    log!("Captura de posição: mouse sobre o ponto + Ctrl+Alt+F11 (Esc cancela)");
    rx
}

/// Tempo esgotado ou editor desistiu.
pub fn abort() {
    ACTIVE.store(false, Ordering::SeqCst);
    REPLY.lock().unwrap().take();
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Conclui com a posição atual do cursor. Chamado pelo hook de teclado.
pub fn pick_at_cursor(vk: u16) {
    let mut pt = POINT { x: 0, y: 0 };
    let result = unsafe { GetCursorPos(&mut pt) != 0 }.then(|| locate(pt)).flatten();
    match &result {
        Some(r) => log!(
            "Posição capturada: ({:.4}, {:.4}) em {}",
            r.x,
            r.y,
            r.process.as_deref().unwrap_or("?")
        ),
        None => log!("Não consegui localizar a janela sob o cursor"),
    }
    finish(result, Some(vk));
}

pub fn cancel_by_user(vk: u16) {
    log!("Captura de posição cancelada");
    finish(None, Some(vk));
}

/// Cancelada pelo editor (nenhuma tecla para engolir).
pub fn cancel_external() {
    if is_active() {
        log!("Captura de posição cancelada pelo editor");
        finish(None, None);
    }
}

/// `true` se o "soltar" desta tecla deve ser engolido.
pub fn take_swallow(vk: u16) -> bool {
    SWALLOW_UP
        .compare_exchange(vk as u32, 0, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
}

fn finish(result: Option<PickResult>, swallow_vk: Option<u16>) {
    ACTIVE.store(false, Ordering::SeqCst);
    if let Some(vk) = swallow_vk {
        SWALLOW_UP.store(vk as u32, Ordering::SeqCst);
    }
    if let Some(tx) = REPLY.lock().unwrap().take() {
        let _ = tx.send(result);
    }
}

fn locate(pt: POINT) -> Option<PickResult> {
    unsafe {
        let child = WindowFromPoint(pt);
        if child.is_null() {
            return None;
        }
        let hwnd = GetAncestor(child, GA_ROOT);
        let mut rc: RECT = std::mem::zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        if GetClientRect(hwnd, &mut rc) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
            return None;
        }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 1 || h <= 1 {
            return None;
        }
        let fx = ((pt.x - origin.x) as f64 / (w - 1) as f64).clamp(0.0, 1.0);
        let fy = ((pt.y - origin.y) as f64 / (h - 1) as f64).clamp(0.0, 1.0);
        let round = |v: f64| (v * 10_000.0).round() / 10_000.0;
        Some(PickResult { process: foreground::process_name(hwnd), x: round(fx), y: round(fy) })
    }
}
