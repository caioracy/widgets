import type { EngineStatus, ProfileEntry } from "../types";
import { RiskBadge, Switch } from "./common";

interface Props {
  entries: ProfileEntry[];
  selected: string | null;
  draftIsNew: boolean;
  draftName: string;
  dirty: boolean;
  status: EngineStatus | null | undefined;
  onSelect: (file: string) => void;
  onNew: () => void;
  onToggle: () => void;
  onStartEngine: () => void;
  onOpenDir: () => void;
}

export function Sidebar(props: Props) {
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-dot" />
        custom-macros
      </div>

      <EngineCard status={props.status} onToggle={props.onToggle} onStart={props.onStartEngine} />

      <div className="list-header">
        <span>Perfis</span>
        <button type="button" className="btn small" onClick={props.onNew}>
          + Novo
        </button>
      </div>

      <ul className="profile-list">
        {props.draftIsNew && (
          <li className="selected">
            <button type="button">
              <span className="entry-name">{props.draftName || "Novo perfil"}</span>
              <span className="entry-sub">não salvo</span>
            </button>
          </li>
        )}
        {props.entries.map((e) => {
          const active = !!e.profile && props.status?.active_profile === e.profile.name;
          const invalid = !!e.error || e.validation?.ok === false;
          const isSelected = props.selected === e.file && !props.draftIsNew;
          return (
            <li key={e.file} className={isSelected ? "selected" : ""}>
              <button type="button" onClick={() => props.onSelect(e.file)}>
                <span className="entry-name">
                  {e.profile?.name ?? e.file}
                  {isSelected && props.dirty && <span className="dirty-dot" title="Alterações não salvas" />}
                </span>
                <span className="entry-sub">
                  {invalid ? <span className="warn-text">⚠ com erro</span> : e.profile?.processes.join(", ")}
                </span>
                <span className="entry-badges">
                  {active && <span className="live-dot" title="Ativo agora" />}
                  {e.profile && <RiskBadge risk={e.profile.max_risk} compact />}
                </span>
              </button>
            </li>
          );
        })}
      </ul>

      <footer className="sidebar-footer">
        <button type="button" className="btn ghost small" onClick={props.onOpenDir}>
          Abrir pasta de perfis
        </button>
      </footer>
    </aside>
  );
}

function EngineCard(props: { status: EngineStatus | null | undefined; onToggle: () => void; onStart: () => void }) {
  const s = props.status;
  if (s === undefined) return <div className="engine-card">Conectando ao motor…</div>;
  if (s === null)
    return (
      <div className="engine-card stopped">
        <div className="engine-line">
          <span className="state-dot off" />
          <strong>Motor parado</strong>
        </div>
        <p className="muted">As macros só funcionam com o motor rodando.</p>
        <button type="button" className="btn primary small" onClick={props.onStart}>
          Iniciar motor
        </button>
      </div>
    );
  const state = !s.enabled ? "off" : s.active_profile ? "active" : "idle";
  return (
    <div className={`engine-card ${state}`}>
      <div className="engine-line">
        <span className={`state-dot ${state}`} />
        <strong>{s.enabled ? "Macros ligadas" : "Macros desligadas"}</strong>
        <div className="spacer" />
        <Switch checked={s.enabled} onChange={props.onToggle} label="Ligar/desligar macros (Ctrl+Alt+F12)" />
      </div>
      <p className="muted">
        {s.active_profile ? (
          <>
            Perfil ativo: <strong>{s.active_profile}</strong>
          </>
        ) : (
          "Nenhum perfil ativo agora"
        )}
      </p>
    </div>
  );
}
