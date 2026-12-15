//! Motor de macros: capta mouse e teclado, aplica o perfil do programa em foco
//! e executa as ações com tempo preciso. Veja docs/DESIGN.md.
//!
//! Uso: macro-engine [--autostart] [pasta-de-perfis]

// Release: sem janela de console (o log vai para arquivo). Debug: com console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Log não bloqueante: a escrita acontece numa thread própria.
macro_rules! log {
    ($($arg:tt)*) => { $crate::logger::write(format!($($arg)*)) };
}

mod app;
mod autostart;
mod executor;
mod foreground;
mod hooks;
mod ipc;
mod logger;
mod picker;
mod profile;
mod tray;
mod util;
mod watcher;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use windows_sys::Win32::Foundation::{GetLastError, BOOL, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, PostThreadMessageW, MB_ICONERROR, MB_OK, WM_QUIT,
};

use util::wide;

static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn on_console_ctrl(_ctrl_type: u32) -> BOOL {
    // Ctrl+C / fechar o console (build debug): encerra o loop da thread principal.
    PostThreadMessageW(MAIN_THREAD.load(Ordering::SeqCst), WM_QUIT, 0, 0);
    1
}

struct Args {
    autostart: bool,
    dir: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut args = Args { autostart: false, dir: None };
    for arg in std::env::args_os().skip(1) {
        if arg == "--autostart" {
            args.autostart = true;
        } else {
            args.dir = Some(PathBuf::from(arg));
        }
    }
    args
}

fn main() {
    let args = parse_args();
    // A checagem vem antes do log: uma segunda cópia não pode recriar o arquivo da primeira.
    if !acquire_single_instance() {
        logger::init(None);
        fatal("O custom-macros já está rodando. Procure o ícone na bandeja do Windows.");
        return;
    }
    let log_path = std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("custom-macros").join("engine.log"));
    logger::init(log_path.clone());
    unsafe {
        // Coordenadas de janela em pixels reais, mesmo com escala de tela.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let Some(dir) = args.dir.or_else(default_profiles_dir) else {
        fatal("Pasta 'profiles' não encontrada. Passe o caminho como argumento.");
        return;
    };
    let dir = std::path::absolute(&dir).unwrap_or(dir);
    log!("Carregando perfis de {}", dir.display());
    let report = profile::load_dir(&dir);
    if report.profiles.is_empty() {
        log!("Nenhum perfil válido: o motor vai rodar sem alterar nada.");
    }

    let enabled = Arc::new(AtomicBool::new(true));
    let busy = Arc::new(AtomicBool::new(false));
    let (tx, worker) = executor::spawn(enabled.clone(), busy.clone());

    MAIN_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    unsafe {
        SetConsoleCtrlHandler(Some(on_console_ctrl), 1);
    }

    log!("Motor ativo. Ctrl+Alt+F12 liga/desliga as macros.");
    let result = app::run(app::Config {
        report,
        dir,
        log_path,
        tx,
        enabled,
        busy,
        show_welcome: !args.autostart,
    });
    if let Err(e) = result {
        fatal(&format!("Erro: {e}"));
    }
    let _ = worker.join();
    log!("Motor encerrado.");
    logger::flush();
}

/// Impede duas cópias do motor (hooks duplicados executariam cada macro duas vezes).
fn acquire_single_instance() -> bool {
    let name = wide("Local\\custom-macros-engine");
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        // O handle fica aberto até o processo terminar.
        !handle.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Registra o erro e mostra uma caixa de mensagem (no release não existe console).
fn fatal(msg: &str) {
    log!("{msg}");
    logger::flush();
    let text = wide(msg);
    let title = wide("custom-macros");
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

/// `profiles/` no diretório atual, ao lado do .exe, ou na raiz do workspace.
fn default_profiles_dir() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("profiles")];
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        candidates.push(exe_dir.join("profiles"));
        candidates.push(exe_dir.join("..").join("..").join("profiles"));
    }
    candidates.into_iter().find(|p| p.is_dir())
}
