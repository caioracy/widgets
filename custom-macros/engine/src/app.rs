//! Estado do motor e loop de mensagens da thread principal: hooks, janela oculta,
//! ícone na bandeja e troca de perfis.
//!
//! Regra de reentrância: chamadas que processam mensagens (menu, Shell_NotifyIcon,
//! ShellExecute) podem fazer os hooks rodarem de novo nesta mesma thread. Por isso essas
//! chamadas nunca acontecem enquanto o estado está emprestado, e os hooks usam
//! `try_borrow` (se o estado estiver ocupado, o evento passa sem alteração).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F12;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    SW_SHOWNORMAL, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CONTEXTMENU, WM_NULL,
    WNDCLASSEXW, WS_OVERLAPPED,
};

use macro_core::input::Input;
use macro_core::ipc::EngineStatus;

use crate::autostart;
use crate::executor::Command;
use crate::foreground;
use crate::hooks;
use crate::ipc;
use crate::profile::{Action, LoadReport, Profile};
use crate::tray::{Tray, TrayState};
use crate::util::wide;
use crate::watcher;

pub const WM_APP_TRAY: u32 = WM_APP + 1;
pub const WM_APP_REFRESH: u32 = WM_APP + 2;
pub const WM_APP_RELOADED: u32 = WM_APP + 3;
pub const WM_APP_TOGGLE: u32 = WM_APP + 4;
pub const WM_APP_RELOAD_REQUEST: u32 = WM_APP + 5;

const NIN_SELECT: u32 = 0x400;
const NIN_KEYSELECT: u32 = 0x401;

const ID_STATUS: usize = 1;
const ID_TOGGLE: usize = 2;
const ID_RELOAD: usize = 3;
const ID_OPEN_PROFILES: usize = 4;
const ID_OPEN_LOG: usize = 5;
const ID_AUTOSTART: usize = 6;
const ID_EXIT: usize = 7;
const ID_EDITOR: usize = 8;

/// Executável do editor, procurado na mesma pasta do motor.
const EDITOR_EXE: &str = "custom-macros-ui.exe";

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub struct Config {
    pub report: LoadReport,
    pub dir: PathBuf,
    pub log_path: Option<PathBuf>,
    pub tx: Sender<Command>,
    pub enabled: Arc<AtomicBool>,
    pub busy: Arc<AtomicBool>,
    pub show_welcome: bool,
}

struct App {
    profiles: Vec<Profile>,
    active: Option<usize>,
    last_process: Option<String>,
    tx: Sender<Command>,
    enabled: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
    /// Gatilho segurado → saída que o motor está segurando no lugar dele.
    remapped: HashMap<Input, Input>,
    /// Gatilhos cujo "soltar" (e repetições) devem ser engolidos.
    swallowed: HashSet<Input>,
    dir: PathBuf,
    log_path: Option<PathBuf>,
    reload_tx: Sender<LoadReport>,
    reload_rx: Receiver<LoadReport>,
}

thread_local! {
    static STATE: RefCell<Option<App>> = const { RefCell::new(None) };
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    STATE.with(|s| {
        let mut guard = s.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

fn with_tray(f: impl FnOnce(&mut Tray)) {
    TRAY.with(|t| {
        if let Ok(mut guard) = t.try_borrow_mut() {
            if let Some(tray) = guard.as_mut() {
                f(tray);
            }
        }
    });
}

/// Envia uma mensagem para a janela principal (seguro em qualquer thread).
pub fn post(msg: u32) {
    let hwnd = MAIN_HWND.load(Ordering::SeqCst);
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as HWND, msg, 0, 0);
        }
    }
}

// ---------- Ciclo de vida ----------

pub fn run(cfg: Config) -> Result<(), String> {
    let (reload_tx, reload_rx) = channel();
    let load_errors = cfg.report.errors;
    let dir = cfg.dir.clone();
    STATE.with(|s| {
        *s.borrow_mut() = Some(App {
            profiles: cfg.report.profiles,
            active: None,
            last_process: None,
            tx: cfg.tx,
            enabled: cfg.enabled,
            busy: cfg.busy,
            remapped: HashMap::new(),
            swallowed: HashSet::new(),
            dir: cfg.dir,
            log_path: cfg.log_path,
            reload_tx: reload_tx.clone(),
            reload_rx,
        })
    });

    let hwnd = create_window()?;
    MAIN_HWND.store(hwnd as isize, Ordering::SeqCst);
    TRAY.with(|t| *t.borrow_mut() = Some(Tray::new(hwnd, WM_APP_TRAY)));

    let result = (|| {
        let _hooks = hooks::install()?;
        on_foreground(unsafe { GetForegroundWindow() });
        refresh_tray();
        if load_errors > 0 {
            notify_load_errors(load_errors);
        } else if cfg.show_welcome {
            with_tray(|t| {
                t.balloon(
                    "custom-macros está rodando",
                    "Clique no ícone para ver o menu. Ctrl+Alt+F12 liga/desliga as macros.",
                    false,
                )
            });
        }
        watcher::spawn(dir, reload_tx);
        with_state(publish_status);
        ipc::spawn();

        let mut msg: MSG = unsafe { zeroed() };
        while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    })();

    // Encerramento: remove o ícone, solta tudo e fecha o canal (a thread executora termina).
    TRAY.with(|t| drop(t.borrow_mut().take()));
    STATE.with(|s| {
        if let Some(app) = s.borrow_mut().take() {
            let _ = app.tx.send(Command::ReleaseAll);
        }
    });
    MAIN_HWND.store(0, Ordering::SeqCst);
    unsafe {
        DestroyWindow(hwnd);
    }
    result
}

fn create_window() -> Result<HWND, String> {
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let class = wide("CustomMacrosEngine");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err("não foi possível registrar a janela do motor".into());
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return Err("não foi possível criar a janela do motor".into());
        }
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::SeqCst);
        Ok(hwnd)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let event = (lparam as u32) & 0xFFFF;
            if event == WM_CONTEXTMENU || event == NIN_SELECT || event == NIN_KEYSELECT {
                show_menu(hwnd);
            }
            0
        }
        WM_APP_REFRESH => {
            refresh_tray();
            0
        }
        WM_APP_RELOADED => {
            apply_reload();
            0
        }
        WM_APP_TOGGLE => {
            toggle_enabled();
            0
        }
        WM_APP_RELOAD_REQUEST => {
            request_reload();
            0
        }
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::SeqCst) => {
            // O Explorer reiniciou: o ícone precisa ser recriado.
            with_tray(|t| t.add());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Atualiza o estado que o IPC entrega ao editor.
fn publish_status(s: &mut App) {
    ipc::publish(EngineStatus {
        version: env!("CARGO_PKG_VERSION").to_string(),
        enabled: s.enabled.load(Ordering::SeqCst),
        active_profile: s.active.map(|i| s.profiles[i].name.clone()),
        foreground: s.last_process.clone(),
        profiles_dir: s.dir.display().to_string(),
        profile_count: s.profiles.len(),
    });
}

// ---------- Bandeja ----------

struct Status {
    enabled: bool,
    profile: Option<String>,
}

fn status() -> Option<Status> {
    with_state(|s| Status {
        enabled: s.enabled.load(Ordering::SeqCst),
        profile: s.active.map(|i| s.profiles[i].name.clone()),
    })
}

fn refresh_tray() {
    let Some(st) = status() else { return };
    let (state, tip) = match (&st.profile, st.enabled) {
        (_, false) => (TrayState::Off, "custom-macros · DESLIGADO".to_string()),
        (Some(name), true) => (TrayState::Active, format!("custom-macros · {name}")),
        (None, true) => (TrayState::Idle, "custom-macros · sem perfil ativo".to_string()),
    };
    with_tray(|t| t.update(state, &tip));
}

fn notify_load_errors(errors: usize) {
    let text = format!("{errors} arquivo(s) de perfil com erro foram ignorados. Veja o log.");
    with_tray(|t| t.balloon("Perfil com erro", &text, true));
}

fn show_menu(hwnd: HWND) {
    let Some(st) = status() else { return };
    let autostart_on = autostart::is_enabled();
    let status_text = match &st.profile {
        Some(name) => format!("Perfil: {name}"),
        None => "Nenhum perfil ativo".to_string(),
    };
    let check = |on: bool| if on { MF_CHECKED } else { 0 };

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        let add = |flags: u32, id: usize, text: &str| {
            let w = wide(text);
            AppendMenuW(menu, flags, id, if flags & MF_SEPARATOR != 0 { null() } else { w.as_ptr() });
        };
        add(MF_STRING | MF_GRAYED, ID_STATUS, &status_text);
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, ID_EDITOR, "Abrir editor");
        add(MF_STRING | check(st.enabled), ID_TOGGLE, "Macros ativas\tCtrl+Alt+F12");
        add(MF_STRING, ID_RELOAD, "Recarregar perfis");
        add(MF_STRING, ID_OPEN_PROFILES, "Abrir pasta de perfis");
        add(MF_STRING, ID_OPEN_LOG, "Abrir log");
        add(MF_STRING | check(autostart_on), ID_AUTOSTART, "Iniciar com o Windows");
        add(MF_SEPARATOR, 0, "");
        add(MF_STRING, ID_EXIT, "Sair");

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        // Necessário para o menu fechar ao clicar fora dele.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        cmd as usize
    };

    match cmd {
        ID_EDITOR => launch_editor(),
        ID_TOGGLE => toggle_enabled(),
        ID_RELOAD => request_reload(),
        ID_OPEN_PROFILES => {
            if let Some(dir) = with_state(|s| s.dir.clone()) {
                open_path(&dir);
            }
        }
        ID_OPEN_LOG => {
            if let Some(Some(path)) = with_state(|s| s.log_path.clone()) {
                open_path(&path);
            }
        }
        ID_AUTOSTART => {
            if let Some(dir) = with_state(|s| s.dir.clone()) {
                let want = !autostart_on;
                match autostart::set(want, &dir) {
                    Ok(()) => log!("Iniciar com o Windows: {}", if want { "ligado" } else { "desligado" }),
                    Err(e) => {
                        log!("Falha ao alterar 'Iniciar com o Windows': {e}");
                        with_tray(|t| t.balloon("Não foi possível alterar", &e, true));
                    }
                }
            }
        }
        ID_EXIT => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}

fn launch_editor() {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(EDITOR_EXE)))
        .filter(|p| p.is_file());
    match exe.map(|p| std::process::Command::new(p).spawn()) {
        Some(Ok(_)) => log!("Editor aberto"),
        Some(Err(e)) => log!("Não consegui abrir o editor: {e}"),
        None => {
            log!("Editor não encontrado ao lado do motor ({EDITOR_EXE})");
            with_tray(|t| {
                t.balloon("Editor não encontrado", "Compile o editor (ver README) na mesma pasta do motor.", true)
            });
        }
    }
}

fn open_path(path: &Path) {
    let verb = wide("open");
    let target = wide(path);
    unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

// ---------- Perfis ----------

fn request_reload() {
    if let Some((dir, tx)) = with_state(|s| (s.dir.clone(), s.reload_tx.clone())) {
        log!("Recarregando perfis…");
        watcher::reload_async(dir, tx);
    }
}

/// Troca a lista de perfis por uma já carregada pela thread de vigilância.
fn apply_reload() {
    let errors = with_state(|s| {
        let mut latest = None;
        while let Ok(report) = s.reload_rx.try_recv() {
            latest = Some(report);
        }
        let report = latest?;
        s.profiles = report.profiles;
        s.active = s
            .last_process
            .as_deref()
            .and_then(|n| s.profiles.iter().position(|p| p.matches(n)));
        log!(
            "Perfis recarregados: {} válido(s); ativo agora: {}",
            s.profiles.len(),
            s.active.map(|i| s.profiles[i].name.as_str()).unwrap_or("nenhum")
        );
        publish_status(s);
        Some(report.errors)
    })
    .flatten();

    if let Some(errors) = errors {
        refresh_tray();
        if errors > 0 {
            notify_load_errors(errors);
        }
    }
}

// ---------- Chamado pelos hooks ----------

/// Decide o que fazer com um evento físico. `true` = bloquear o evento original.
pub fn handle_input(input: Input, down: bool) -> bool {
    with_state(|s| {
        if !down {
            if let Some(target) = s.remapped.remove(&input) {
                let _ = s.tx.send(Command::Release(target));
                return true;
            }
            return s.swallowed.remove(&input);
        }

        // Repetição automática de uma tecla que já está sendo tratada.
        if let Some(&target) = s.remapped.get(&input) {
            let _ = s.tx.send(Command::Press(target));
            return true;
        }
        if s.swallowed.contains(&input) {
            return true;
        }

        if !s.enabled.load(Ordering::SeqCst) {
            return false;
        }
        let Some(idx) = s.active else { return false };
        let profile = &s.profiles[idx];
        match profile.binds.get(&input) {
            None => false,
            Some(Action::Remap(target)) => {
                let target = *target;
                s.remapped.insert(input, target);
                let _ = s.tx.send(Command::Press(target));
                true
            }
            Some(Action::Sequence(steps)) => {
                if s.busy.load(Ordering::SeqCst) {
                    log!("{input:?}: sequência anterior ainda rodando, disparo ignorado");
                } else {
                    log!("{input:?}: executando sequência ({} passos)", steps.len());
                    let _ = s.tx.send(Command::Run(steps.clone(), profile.press));
                }
                s.swallowed.insert(input);
                true
            }
        }
    })
    .unwrap_or(false)
}

/// Liga/desliga as macros. `from_hotkey`: veio do Ctrl+Alt+F12 (o F12 solto deve ser engolido).
pub fn toggle_enabled_hotkey() {
    toggle(true);
}

pub fn toggle_enabled() {
    toggle(false);
}

fn toggle(from_hotkey: bool) {
    with_state(|s| {
        let now_enabled = !s.enabled.load(Ordering::SeqCst);
        s.enabled.store(now_enabled, Ordering::SeqCst);
        if from_hotkey {
            // O F12 do atalho não deve chegar ao jogo quando for solto.
            s.swallowed.insert(Input::Key(VK_F12));
        }
        if now_enabled {
            log!("Macros LIGADAS");
        } else {
            let _ = s.tx.send(Command::ReleaseAll);
            log!("Macros DESLIGADAS (emergência)");
        }
        publish_status(s);
    });
    post(WM_APP_REFRESH);
}

pub fn on_foreground(hwnd: HWND) {
    // O menu da bandeja pega o foco por um instante: isso não conta como troca de programa.
    if foreground::is_own_window(hwnd) {
        return;
    }
    let name = foreground::process_name(hwnd);
    let changed = with_state(|s| {
        if name == s.last_process {
            return false;
        }
        log!("Foco: {}", name.as_deref().unwrap_or("?"));
        let new_active = name
            .as_deref()
            .and_then(|n| s.profiles.iter().position(|p| p.matches(n)));
        s.last_process = name;
        let changed = new_active != s.active;
        if changed {
            s.active = new_active;
            match new_active {
                Some(i) => log!("Perfil ativo: {}", s.profiles[i].name),
                None => log!("Sem perfil para este programa: macros inativas"),
            }
        }
        publish_status(s);
        changed
    });
    if changed == Some(true) {
        post(WM_APP_REFRESH);
    }
}
