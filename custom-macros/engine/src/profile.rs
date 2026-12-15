//! Perfis por jogo: leitura dos arquivos TOML, validação e cálculo de risco.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use crate::input::Input;

/// Nível de risco de uma ação. Calculado pelo motor, nunca declarado pelo autor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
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

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Risk::Green => "verde",
            Risk::Yellow => "amarelo",
            Risk::Red => "vermelho",
        })
    }
}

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

// ---------- Formato do arquivo ----------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    name: String,
    processes: Vec<String>,
    #[serde(default)]
    max_risk: Risk,
    #[serde(default)]
    #[allow(dead_code)] // informativo; será exibido pela interface
    anticheat: Option<String>,
    #[serde(default = "default_press_ms")]
    press_ms: u64,
    #[serde(default, rename = "bind")]
    binds: Vec<BindFile>,
}

fn default_press_ms() -> u64 {
    15
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindFile {
    trigger: String,
    remap: Option<String>,
    sequence: Option<Vec<StepFile>>,
    note: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StepFile {
    Click(ClickStep),
    Tap(TapStep),
    Down(DownStep),
    Up(UpStep),
    Wait(WaitStep),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClickStep {
    click: String,
    at: Option<[f64; 2]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TapStep {
    tap: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DownStep {
    down: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpStep {
    up: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaitStep {
    wait: u64,
}

const MAX_WAIT_MS: u64 = 10_000;
const MAX_PRESS_MS: u64 = 500;

// ---------- Carregamento ----------

pub struct LoadReport {
    pub profiles: Vec<Profile>,
    /// Arquivos ignorados por erro (detalhes no log).
    pub errors: usize,
}

pub fn load_dir(dir: &Path) -> LoadReport {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            log!("Não foi possível ler {}: {e}", dir.display());
            return LoadReport { profiles: Vec::new(), errors: 1 };
        }
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml")))
        .collect();
    paths.sort();

    let mut report = LoadReport { profiles: Vec::new(), errors: 0 };
    for path in paths {
        match load_file(&path) {
            Ok(p) => {
                log!(
                    "Perfil \"{}\" → {} · {} atalho(s) ativo(s)",
                    p.name,
                    p.processes.join(", "),
                    p.binds.len()
                );
                report.profiles.push(p);
            }
            Err(e) => {
                log!("Ignorando {}: {e}", path.display());
                report.errors += 1;
            }
        }
    }
    report
}

fn load_file(path: &Path) -> Result<Profile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let file: ProfileFile = toml::from_str(&text).map_err(|e| e.to_string())?;
    compile(file)
}

fn compile(f: ProfileFile) -> Result<Profile, String> {
    if f.processes.is_empty() {
        return Err("a lista 'processes' está vazia".into());
    }
    if f.press_ms > MAX_PRESS_MS {
        return Err(format!("press_ms máximo é {MAX_PRESS_MS}"));
    }

    let mut binds = HashMap::new();
    for (i, b) in f.binds.into_iter().enumerate() {
        let label = b.note.clone().unwrap_or_else(|| format!("atalho #{}", i + 1));
        let trigger = parse_input(&b.trigger).map_err(|e| format!("{label}: {e}"))?;
        let action = match (b.remap, b.sequence) {
            (Some(target), None) => {
                Action::Remap(parse_input(&target).map_err(|e| format!("{label}: {e}"))?)
            }
            (None, Some(steps)) => {
                if steps.is_empty() {
                    return Err(format!("{label}: sequência vazia"));
                }
                let steps = steps
                    .into_iter()
                    .map(compile_step)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("{label}: {e}"))?;
                Action::Sequence(steps.into())
            }
            _ => return Err(format!("{label}: use 'remap' OU 'sequence' (exatamente um)")),
        };

        if !b.enabled {
            log!("  [{}] {label}: desativado no arquivo", f.name);
            continue;
        }
        let risk = action.risk();
        if risk > f.max_risk {
            log!(
                "  [{}] {label}: BLOQUEADO (risco {risk}; este jogo permite até {})",
                f.name,
                f.max_risk
            );
            continue;
        }
        if binds.insert(trigger, action).is_some() {
            return Err(format!("gatilho '{}' usado mais de uma vez", b.trigger));
        }
    }

    Ok(Profile {
        name: f.name,
        processes: f.processes.iter().map(|p| p.to_ascii_lowercase()).collect(),
        press: Duration::from_millis(f.press_ms),
        binds,
    })
}

fn compile_step(s: StepFile) -> Result<Step, String> {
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
