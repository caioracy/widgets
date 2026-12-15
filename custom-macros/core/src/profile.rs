//! Perfis por jogo: formato do arquivo (TOML), validação, cálculo de risco e escrita.

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::input::Input;

pub const DEFAULT_PRESS_MS: u64 = 15;
pub const MAX_WAIT_MS: u64 = 10_000;
pub const MAX_PRESS_MS: u64 = 500;
pub const MAX_STEPS: usize = 200;

/// Nível de risco de uma ação. Calculado pelo motor, nunca declarado pelo autor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Uma entrada → uma saída.
    #[default]
    Green,
    /// Uma entrada → várias saídas (sequência).
    Yellow,
    /// Reservado: o motor não implementa nada neste nível.
    Red,
}

impl Risk {
    pub fn as_str(self) -> &'static str {
        match self {
            Risk::Green => "green",
            Risk::Yellow => "yellow",
            Risk::Red => "red",
        }
    }
}

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Risk::Green => "verde",
            Risk::Yellow => "amarelo",
            Risk::Red => "vermelho",
        })
    }
}

// ---------- Formato do arquivo (também usado em JSON pelo editor) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileFile {
    pub name: String,
    pub processes: Vec<String>,
    #[serde(default)]
    pub max_risk: Risk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anticheat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default = "default_press_ms")]
    pub press_ms: u64,
    #[serde(default, rename = "bind")]
    pub binds: Vec<BindFile>,
}

fn default_press_ms() -> u64 {
    DEFAULT_PRESS_MS
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindFile {
    pub trigger: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remap: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Vec<StepFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StepFile {
    Click(ClickStep),
    Tap(TapStep),
    Down(DownStep),
    Up(UpStep),
    Wait(WaitStep),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClickStep {
    pub click: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapStep {
    pub tap: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownStep {
    pub down: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpStep {
    pub up: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitStep {
    pub wait: u64,
}

// ---------- Forma compilada (usada pelo motor) ----------

#[derive(Debug, Clone)]
pub enum Step {
    Tap(Input),
    Down(Input),
    Up(Input),
    /// Clique; `at` em frações (0..1) da área da janela em foco.
    Click { button: Input, at: Option<(f64, f64)> },
    Wait(Duration),
}

#[derive(Debug, Clone)]
pub enum Action {
    Remap(Input),
    Sequence(Arc<[Step]>),
}

impl Action {
    pub fn risk(&self) -> Risk {
        match self {
            Action::Remap(_) => Risk::Green,
            Action::Sequence(_) => Risk::Yellow,
        }
    }
}

pub struct Profile {
    pub name: String,
    /// Nomes de executável em minúsculas.
    pub processes: Vec<String>,
    /// Tempo que cada tecla ou clique fica pressionado.
    pub press: Duration,
    pub binds: HashMap<Input, Action>,
}

impl Profile {
    pub fn matches(&self, process: &str) -> bool {
        self.processes.iter().any(|p| p == process)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BindState {
    Active,
    /// `enabled = false` no arquivo.
    Disabled,
    /// Risco acima do `max_risk` do perfil.
    Blocked,
}

/// Situação de cada atalho, na mesma ordem do arquivo.
#[derive(Debug, Clone, Serialize)]
pub struct BindStatus {
    pub label: String,
    pub risk: Risk,
    pub state: BindState,
}

pub struct Compiled {
    pub profile: Profile,
    pub binds: Vec<BindStatus>,
}

// ---------- Leitura e validação ----------

pub fn parse_str(text: &str) -> Result<ProfileFile, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

pub fn read_file(path: &Path) -> Result<ProfileFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse_str(&text)
}

/// Valida o perfil e gera a forma usada pelo motor. Erros invalidam o perfil inteiro.
pub fn compile(f: &ProfileFile) -> Result<Compiled, String> {
    if f.name.trim().is_empty() {
        return Err("o perfil precisa de um nome".into());
    }
    let processes: Vec<String> = f
        .processes
        .iter()
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    if processes.is_empty() {
        return Err("informe pelo menos um executável em 'processes'".into());
    }
    if f.press_ms > MAX_PRESS_MS {
        return Err(format!("press_ms máximo é {MAX_PRESS_MS}"));
    }
    if f.max_risk == Risk::Red {
        return Err("max_risk = \"red\" não é permitido".into());
    }

    let mut binds = HashMap::new();
    let mut statuses = Vec::with_capacity(f.binds.len());
    for (i, b) in f.binds.iter().enumerate() {
        let label = match b.note.as_deref().map(str::trim) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("atalho #{}", i + 1),
        };
        let trigger = parse_input(&b.trigger).map_err(|e| format!("{label}: {e}"))?;
        let action = match (&b.remap, &b.sequence) {
            (Some(target), None) => {
                Action::Remap(parse_input(target).map_err(|e| format!("{label}: {e}"))?)
            }
            (None, Some(steps)) => {
                if steps.is_empty() {
                    return Err(format!("{label}: sequência vazia"));
                }
                if steps.len() > MAX_STEPS {
                    return Err(format!("{label}: máximo de {MAX_STEPS} passos"));
                }
                let steps = steps
                    .iter()
                    .map(compile_step)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("{label}: {e}"))?;
                Action::Sequence(steps.into())
            }
            _ => return Err(format!("{label}: use 'remap' OU 'sequence' (exatamente um)")),
        };

        let risk = action.risk();
        let state = if !b.enabled {
            BindState::Disabled
        } else if risk > f.max_risk {
            BindState::Blocked
        } else {
            BindState::Active
        };
        if state == BindState::Active && binds.insert(trigger, action).is_some() {
            return Err(format!("{label}: o gatilho '{}' já é usado por outro atalho ativo", b.trigger));
        }
        statuses.push(BindStatus { label, risk, state });
    }

    Ok(Compiled {
        profile: Profile {
            name: f.name.trim().to_string(),
            processes,
            press: Duration::from_millis(f.press_ms),
            binds,
        },
        binds: statuses,
    })
}

fn compile_step(s: &StepFile) -> Result<Step, String> {
    Ok(match s {
        StepFile::Tap(t) => Step::Tap(parse_input(&t.tap)?),
        StepFile::Down(d) => Step::Down(parse_input(&d.down)?),
        StepFile::Up(u) => Step::Up(parse_input(&u.up)?),
        StepFile::Wait(w) => {
            if w.wait > MAX_WAIT_MS {
                return Err(format!("espera máxima é {MAX_WAIT_MS} ms"));
            }
            Step::Wait(Duration::from_millis(w.wait))
        }
        StepFile::Click(c) => {
            let button = parse_input(&c.click)?;
            if !matches!(button, Input::Mouse(_)) {
                return Err(format!("'click' precisa de um botão do mouse, não '{}'", c.click));
            }
            let at = match c.at {
                Some([x, y]) => {
                    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                        return Err("'at' usa frações da janela entre 0.0 e 1.0".into());
                    }
                    Some((x, y))
                }
                None => None,
            };
            Step::Click { button, at }
        }
    })
}

fn parse_input(s: &str) -> Result<Input, String> {
    Input::parse(s).ok_or_else(|| format!("tecla/botão desconhecido: '{s}'"))
}

// ---------- Escrita ----------

/// Gera o TOML no mesmo estilo dos arquivos escritos à mão (sequências em linhas inline).
pub fn to_toml(p: &ProfileFile) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "# Perfil do custom-macros. Pode editar à mão: o motor recarrega ao salvar.");
    let _ = writeln!(o, "name = {}", quote(&p.name));
    let processes: Vec<String> = p.processes.iter().map(|s| quote(s)).collect();
    let _ = writeln!(o, "processes = [{}]", processes.join(", "));
    let _ = writeln!(o, "max_risk = {}", quote(p.max_risk.as_str()));
    if let Some(a) = p.anticheat.as_deref().filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(o, "anticheat = {}", quote(a));
    }
    if let Some(n) = p.notes.as_deref().filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(o, "notes = {}", quote(n));
    }
    let _ = writeln!(o, "press_ms = {}", p.press_ms);

    for b in &p.binds {
        let _ = writeln!(o, "\n[[bind]]");
        if let Some(n) = b.note.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = writeln!(o, "note = {}", quote(n));
        }
        let _ = writeln!(o, "trigger = {}", quote(&b.trigger));
        if !b.enabled {
            let _ = writeln!(o, "enabled = false");
        }
        if let Some(r) = &b.remap {
            let _ = writeln!(o, "remap = {}", quote(r));
        }
        if let Some(steps) = &b.sequence {
            let _ = writeln!(o, "sequence = [");
            for s in steps {
                let _ = writeln!(o, "  {},", step_inline(s));
            }
            let _ = writeln!(o, "]");
        }
    }
    o
}

fn step_inline(s: &StepFile) -> String {
    match s {
        StepFile::Tap(t) => format!("{{ tap = {} }}", quote(&t.tap)),
        StepFile::Down(d) => format!("{{ down = {} }}", quote(&d.down)),
        StepFile::Up(u) => format!("{{ up = {} }}", quote(&u.up)),
        StepFile::Wait(w) => format!("{{ wait = {} }}", w.wait),
        StepFile::Click(c) => match c.at {
            Some([x, y]) => format!("{{ click = {}, at = [{}, {}] }}", quote(&c.click), frac(x), frac(y)),
            None => format!("{{ click = {} }}", quote(&c.click)),
        },
    }
}

/// String TOML com escape correto.
fn quote(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// Fração com até 4 casas, sempre com ponto decimal (ex.: `1.0`, `0.3125`).
fn frac(v: f64) -> String {
    format!("{:?}", (v * 10_000.0).round() / 10_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
name = "Teste"
processes = ["Jogo.exe"]
max_risk = "green"
notes = "linha 1\nlinha \"2\""

[[bind]]
trigger = "mouse_x1"
remap = "f"

[[bind]]
note = "time"
trigger = "mouse_x2"
sequence = [
  { click = "mouse_left", at = [0.3, 1] },
  { wait = 150 },
  { tap = "enter" },
]
"#;

    #[test]
    fn compila_e_bloqueia_por_risco() {
        let f = parse_str(SAMPLE).unwrap();
        let c = compile(&f).unwrap();
        assert_eq!(c.profile.processes, vec!["jogo.exe"]);
        assert_eq!(c.binds[0].state, BindState::Active);
        assert_eq!(c.binds[1].risk, Risk::Yellow);
        assert_eq!(c.binds[1].state, BindState::Blocked);
        assert_eq!(c.profile.binds.len(), 1);
    }

    #[test]
    fn escrita_e_leitura_sao_equivalentes() {
        let f = parse_str(SAMPLE).unwrap();
        let text = to_toml(&f);
        let again = parse_str(&text).unwrap();
        assert_eq!(to_toml(&again), text);
        assert!(text.contains("at = [0.3, 1.0]"));
        assert_eq!(again.notes.as_deref(), Some("linha 1\nlinha \"2\""));
    }

    #[test]
    fn gatilho_repetido_so_conta_entre_ativos() {
        let mut f = parse_str(SAMPLE).unwrap();
        f.max_risk = Risk::Yellow;
        f.binds[1].trigger = "mouse_x1".into();
        assert!(compile(&f).is_err());
        f.binds[1].enabled = false;
        assert!(compile(&f).is_ok());
    }

    #[test]
    fn json_do_editor() {
        let json = r#"{"name":"A","processes":["a.exe"],"max_risk":"yellow","press_ms":15,
            "bind":[{"trigger":"f8","enabled":true,"sequence":[{"click":"mouse_left","at":null},{"wait":10}]}]}"#;
        let f: ProfileFile = serde_json::from_str(json).unwrap();
        let c = compile(&f).unwrap();
        assert_eq!(c.binds[0].state, BindState::Active);
        // Ida e volta em JSON preserva os passos.
        let back: ProfileFile = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(to_toml(&back), to_toml(&f));
    }
}
