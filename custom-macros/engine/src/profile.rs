//! Carrega a pasta de perfis usando o formato e a validação do `macro-core`.

use std::path::Path;

pub use macro_core::profile::{Action, Profile, Step};
use macro_core::profile::{self as core_profile, BindState};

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
        let result = core_profile::read_file(&path).and_then(|f| core_profile::compile(&f));
        match result {
            Ok(compiled) => {
                let p = compiled.profile;
                for b in &compiled.binds {
                    match b.state {
                        BindState::Active => {}
                        BindState::Disabled => log!("  [{}] {}: desativado no arquivo", p.name, b.label),
                        BindState::Blocked => log!(
                            "  [{}] {}: BLOQUEADO (risco {}; este jogo permite menos)",
                            p.name,
                            b.label,
                            b.risk
                        ),
                    }
                }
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
