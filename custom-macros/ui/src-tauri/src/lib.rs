//! Backend do editor: lê e grava os perfis (com a mesma validação do motor)
//! e conversa com o motor pelo named pipe.

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use macro_core::ipc::{EngineStatus, PickResult, Request, Response, PIPE_NAME};
use macro_core::profile::{self, BindStatus, ProfileFile};
use serde::Serialize;
use tauri::Manager;

mod windows_list;

const ENGINE_EXE: &str = "macro-engine.exe";
const ERROR_PIPE_BUSY: i32 = 231;

// ---------- IPC com o motor ----------

/// `Ok(None)` = motor não está rodando.
fn ipc(request: &Request) -> Result<Option<Response>, String> {
    let mut attempts = 0;
    let file = loop {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(f) => break f,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempts < 20 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("não consegui falar com o motor: {e}")),
        }
    };
    let mut line = serde_json::to_string(request).map_err(|e| e.to_string())?;
    line.push('\n');
    (&file).write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(&file).read_line(&mut reply).map_err(|e| e.to_string())?;
    serde_json::from_str(reply.trim()).map(Some).map_err(|e| format!("resposta inválida do motor: {e}"))
}

fn ipc_status(request: &Request) -> Result<Option<EngineStatus>, String> {
    match ipc(request)? {
        None => Ok(None),
        Some(Response::Status(s)) => Ok(Some(s)),
        Some(Response::Error { message }) => Err(message),
        Some(_) => Err("resposta inesperada do motor".into()),
    }
}

#[tauri::command]
fn engine_status() -> Result<Option<EngineStatus>, String> {
    ipc_status(&Request::Status)
}

#[tauri::command]
fn engine_toggle() -> Result<Option<EngineStatus>, String> {
    ipc_status(&Request::Toggle)
}

#[tauri::command]
fn engine_reload() -> Result<(), String> {
    match ipc(&Request::Reload)? {
        Some(Response::Error { message }) => Err(message),
        _ => Ok(()),
    }
}

/// Espera o usuário apontar um ponto (Ctrl+Alt+F11). `None` = cancelado ou tempo esgotado.
#[tauri::command]
async fn pick_point() -> Result<Option<PickResult>, String> {
    tauri::async_runtime::spawn_blocking(|| match ipc(&Request::Pick { timeout_ms: 60_000 })? {
        None => Err("o motor não está rodando".to_string()),
        Some(Response::Picked(p)) => Ok(Some(p)),
        Some(Response::Cancelled) => Ok(None),
        Some(Response::Error { message }) => Err(message),
        Some(_) => Err("resposta inesperada do motor".into()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_pick() -> Result<(), String> {
    ipc(&Request::CancelPick).map(|_| ())
}

#[tauri::command]
fn start_engine() -> Result<(), String> {
    let exe = exe_dir().map(|d| d.join(ENGINE_EXE)).filter(|p| p.is_file());
    let Some(exe) = exe else {
        return Err(format!("{ENGINE_EXE} não encontrado ao lado do editor"));
    };
    let mut cmd = std::process::Command::new(exe);
    if let Ok(dir) = find_profiles_dir() {
        cmd.arg(dir);
    }
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------- Perfis ----------

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from))
}

/// Mesma pasta que o motor usa; se ele não estiver rodando, os mesmos lugares de busca.
fn find_profiles_dir() -> Result<PathBuf, String> {
    if let Ok(Some(status)) = ipc_status(&Request::Status) {
        if !status.profiles_dir.is_empty() {
            return Ok(PathBuf::from(status.profiles_dir));
        }
    }
    let mut candidates = vec![PathBuf::from("profiles"), PathBuf::from("../../profiles")];
    if let Some(d) = exe_dir() {
        candidates.push(d.join("profiles"));
        candidates.push(d.join("..").join("..").join("profiles"));
    }
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .ok_or_else(|| "pasta 'profiles' não encontrada".to_string())
}

/// Só aceita um nome de arquivo simples `.toml`, sem caminhos.
fn safe_file_name(name: &str) -> Result<&str, String> {
    let ok = name.ends_with(".toml")
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && name.len() <= 120;
    if ok { Ok(name) } else { Err(format!("nome de arquivo inválido: {name}")) }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'î' | 'ì' | 'ï' => 'i',
            'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o',
            'ú' | 'û' | 'ù' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').chars().take(60).collect::<String>();
    if out.is_empty() { "perfil".into() } else { out }
}

#[derive(Serialize)]
struct Validation {
    ok: bool,
    error: Option<String>,
    binds: Vec<BindStatus>,
}

fn validate(p: &ProfileFile) -> Validation {
    match profile::compile(p) {
        Ok(c) => Validation { ok: true, error: None, binds: c.binds },
        Err(e) => Validation { ok: false, error: Some(e), binds: Vec::new() },
    }
}

#[derive(Serialize)]
struct ProfileEntry {
    file: String,
    profile: Option<ProfileFile>,
    /// Erro de leitura (TOML inválido).
    error: Option<String>,
    validation: Option<Validation>,
}

#[derive(Serialize)]
struct ProfileList {
    dir: String,
    entries: Vec<ProfileEntry>,
}

#[tauri::command]
fn list_profiles() -> Result<ProfileList, String> {
    let dir = find_profiles_dir()?;
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml")))
        .collect();
    files.sort();
    let entries = files
        .iter()
        .map(|path| {
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match profile::read_file(path) {
                Ok(p) => ProfileEntry { file, validation: Some(validate(&p)), profile: Some(p), error: None },
                Err(e) => ProfileEntry { file, profile: None, error: Some(e), validation: None },
            }
        })
        .collect();
    Ok(ProfileList { dir: dir.display().to_string(), entries })
}

#[tauri::command]
fn validate_profile(profile: ProfileFile) -> Validation {
    validate(&profile)
}

/// Grava (só se for válido). `file = None` cria um arquivo novo a partir do nome.
#[tauri::command]
fn save_profile(file: Option<String>, profile: ProfileFile) -> Result<String, String> {
    if let Some(e) = validate(&profile).error {
        return Err(e);
    }
    let dir = find_profiles_dir()?;
    let file = match file {
        Some(f) => safe_file_name(&f)?.to_string(),
        None => unique_name(&dir, &slug(&profile.name)),
    };
    let text = profile::to_toml(&profile);
    // Grava num temporário e renomeia: o motor nunca lê um arquivo pela metade.
    let tmp = dir.join(format!(".{file}.tmp"));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(&file)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(file)
}

fn unique_name(dir: &Path, base: &str) -> String {
    let mut name = format!("{base}.toml");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{base}-{n}.toml");
        n += 1;
    }
    name
}

#[tauri::command]
fn delete_profile(file: String) -> Result<(), String> {
    let dir = find_profiles_dir()?;
    std::fs::remove_file(dir.join(safe_file_name(&file)?)).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_windows() -> Vec<windows_list::OpenWindow> {
    windows_list::list()
}

#[tauri::command]
fn open_profiles_dir() -> Result<(), String> {
    let dir = find_profiles_dir()?;
    std::process::Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---------- App ----------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Segunda abertura (ex.: menu da bandeja): traz a janela existente para a frente.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .invoke_handler(tauri::generate_handler![
            engine_status,
            engine_toggle,
            engine_reload,
            pick_point,
            cancel_pick,
            start_engine,
            list_profiles,
            validate_profile,
            save_profile,
            delete_profile,
            list_windows,
            open_profiles_dir,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o editor");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_de_arquivo() {
        assert_eq!(slug("Wardogs: Season 3!"), "wardogs-season-3");
        assert_eq!(slug("Configuração Ação"), "configuracao-acao");
        assert_eq!(slug("***"), "perfil");
        assert!(safe_file_name("a.toml").is_ok());
        assert!(safe_file_name("..\\x.toml").is_err());
        assert!(safe_file_name(".hidden.toml").is_err());
        assert!(safe_file_name("a.txt").is_err());
    }
}
