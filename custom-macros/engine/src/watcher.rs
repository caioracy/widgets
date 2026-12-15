//! Recarrega os perfis quando os arquivos da pasta mudam.
//! A leitura acontece nesta thread; a thread principal só troca a lista pronta.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::{
    FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE,
};
use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

use crate::app;
use crate::profile::{self, LoadReport};
use crate::util::wide;

/// Editores costumam gravar o arquivo em várias etapas: espera esse tempo sem mudanças antes de ler.
const DEBOUNCE_MS: u32 = 300;

pub fn spawn(dir: PathBuf, tx: Sender<LoadReport>) {
    let result = thread::Builder::new().name("watcher".into()).spawn(move || unsafe {
        let wdir = wide(&dir);
        let handle = FindFirstChangeNotificationW(
            wdir.as_ptr(),
            0,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
        );
        if handle == INVALID_HANDLE_VALUE {
            log!("Não consegui vigiar {}: use 'Recarregar perfis' no menu", dir.display());
            return;
        }
        loop {
            if WaitForSingleObject(handle, INFINITE) != WAIT_OBJECT_0 {
                return;
            }
            loop {
                if FindNextChangeNotification(handle) == 0 {
                    return;
                }
                if WaitForSingleObject(handle, DEBOUNCE_MS) == WAIT_TIMEOUT {
                    break;
                }
            }
            log!("Alteração detectada nos perfis, recarregando…");
            reload_now(&dir, &tx);
        }
    });
    if let Err(e) = result {
        log!("Não consegui criar a thread de vigilância: {e}");
    }
}

/// Recarga manual (menu da bandeja), fora da thread principal.
pub fn reload_async(dir: PathBuf, tx: Sender<LoadReport>) {
    thread::spawn(move || reload_now(&dir, &tx));
}

fn reload_now(dir: &Path, tx: &Sender<LoadReport>) {
    let report = profile::load_dir(dir);
    if tx.send(report).is_ok() {
        app::post(app::WM_APP_RELOADED);
    }
}
