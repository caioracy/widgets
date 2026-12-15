//! Log assíncrono para o console (se houver) e para um arquivo.
//! Os hooks de baixo nível não podem esperar a escrita, então tudo passa por um canal.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::time::Instant;

enum Msg {
    Line(String),
    Flush(Sender<()>),
}

static START: OnceLock<Instant> = OnceLock::new();
static TX: OnceLock<Sender<Msg>> = OnceLock::new();

/// Inicia a thread de log. O arquivo é recriado a cada execução.
pub fn init(file: Option<PathBuf>) {
    START.get_or_init(Instant::now);
    let (tx, rx) = channel::<Msg>();
    std::thread::Builder::new()
        .name("log".into())
        .spawn(move || {
            let mut file = file.and_then(|path| {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                File::create(path).ok()
            });
            for msg in rx {
                match msg {
                    Msg::Line(line) => {
                        // Sem console (build release), a escrita no stdout é ignorada.
                        let _ = writeln!(std::io::stdout().lock(), "{line}");
                        if let Some(f) = file.as_mut() {
                            let _ = writeln!(f, "{line}");
                            let _ = f.flush();
                        }
                    }
                    Msg::Flush(ack) => {
                        let _ = ack.send(());
                    }
                }
            }
        })
        .expect("não foi possível criar a thread de log");
    let _ = TX.set(tx);
}

pub fn write(msg: String) {
    let t = START.get().map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
    let line = format!("[{t:>9.3}s] {msg}");
    match TX.get() {
        Some(tx) => {
            let _ = tx.send(Msg::Line(line));
        }
        None => println!("{line}"),
    }
}

/// Espera a thread de log escrever tudo o que estiver pendente.
pub fn flush() {
    if let Some(tx) = TX.get() {
        let (ack_tx, ack_rx) = channel();
        if tx.send(Msg::Flush(ack_tx)).is_ok() {
            let _ = ack_rx.recv();
        }
    }
}
