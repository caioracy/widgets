//! Servidor IPC para o editor: named pipe local, uma linha JSON por pedido.
//! Cada conexão é atendida numa thread própria, então uma captura de posição demorada
//! não trava os pedidos de status.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use macro_core::ipc::{EngineStatus, Request, Response, PIPE_NAME};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

use crate::app;
use crate::picker;
use crate::util::wide;

const MAX_PICK_MS: u64 = 120_000;

/// Último estado publicado pela thread principal.
static STATUS: Mutex<Option<EngineStatus>> = Mutex::new(None);

pub fn publish(status: EngineStatus) {
    *STATUS.lock().unwrap() = Some(status);
}

fn current_status() -> EngineStatus {
    STATUS.lock().unwrap().clone().unwrap_or_default()
}

pub fn spawn() {
    let result = thread::Builder::new().name("ipc".into()).spawn(|| {
        let name = wide(PIPE_NAME);
        loop {
            let handle = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    PIPE_UNLIMITED_INSTANCES,
                    4096,
                    4096,
                    0,
                    null(),
                )
            };
            if handle == INVALID_HANDLE_VALUE {
                log!("IPC indisponível (erro {}); o editor não vai ver o status", unsafe { GetLastError() });
                return;
            }
            let connected = unsafe {
                ConnectNamedPipe(handle, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED
            };
            if !connected {
                unsafe { CloseHandle(handle) };
                continue;
            }
            let raw = handle as usize;
            let _ = thread::Builder::new().name("ipc-client".into()).spawn(move || serve(raw));
        }
    });
    if let Err(e) = result {
        log!("Não consegui iniciar o IPC: {e}");
    }
}

fn serve(raw: usize) {
    // O File assume o handle e o fecha ao sair.
    let file = unsafe { File::from_raw_handle(raw as RawHandle) };
    let mut line = String::new();
    if BufReader::new(&file).read_line(&mut line).is_err() {
        return;
    }
    let response = match serde_json::from_str::<Request>(line.trim()) {
        Ok(request) => handle(request),
        Err(e) => Response::Error { message: format!("pedido inválido: {e}") },
    };
    let mut out = serde_json::to_string(&response).unwrap_or_else(|_| "{\"type\":\"error\",\"message\":\"?\"}".into());
    out.push('\n');
    let mut writer = &file;
    if writer.write_all(out.as_bytes()).is_ok() {
        // FlushFileBuffers: espera o editor ler tudo antes de fechar.
        let _ = file.sync_all();
    }
}

fn handle(request: Request) -> Response {
    match request {
        Request::Status => Response::Status(current_status()),
        Request::Toggle => {
            app::post(app::WM_APP_TOGGLE);
            // A troca acontece na thread principal; dá tempo de o status refletir.
            thread::sleep(Duration::from_millis(60));
            Response::Status(current_status())
        }
        Request::Reload => {
            app::post(app::WM_APP_RELOAD_REQUEST);
            Response::Ok
        }
        Request::CancelPick => {
            picker::cancel_external();
            Response::Ok
        }
        Request::Pick { timeout_ms } => {
            let rx = picker::begin();
            let timeout = Duration::from_millis(timeout_ms.clamp(1_000, MAX_PICK_MS));
            match rx.recv_timeout(timeout) {
                Ok(Some(result)) => Response::Picked(result),
                Ok(None) => Response::Cancelled,
                Err(_) => {
                    picker::abort();
                    log!("Captura de posição: tempo esgotado");
                    Response::Cancelled
                }
            }
        }
    }
}
