//! Protocolo entre editor e motor: uma linha JSON de pedido, uma linha JSON de resposta,
//! por um named pipe local (clientes remotos são recusados).

use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\custom-macros-engine";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Status,
    Toggle,
    Reload,
    /// Espera o usuário apontar um ponto numa janela (Ctrl+Alt+F11) ou cancelar (Esc).
    Pick { timeout_ms: u64 },
    /// O editor desistiu da captura em andamento.
    CancelPick,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngineStatus {
    pub version: String,
    pub enabled: bool,
    pub active_profile: Option<String>,
    /// Executável em primeiro plano (minúsculas).
    pub foreground: Option<String>,
    pub profiles_dir: String,
    pub profile_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PickResult {
    /// Executável dono da janela apontada.
    pub process: Option<String>,
    /// Posição em frações (0..1) da área da janela.
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Status(EngineStatus),
    Picked(PickResult),
    Cancelled,
    Ok,
    Error { message: String },
}
