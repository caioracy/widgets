import type { EngineStatus, ProfileEntry } from "../types";
import { PlusIcon, Switch } from "./ui";

interface Props {
  entries: ProfileEntry[];
  selected: string | null;
  status: EngineStatus | null | undefined;
  onSelect: (file: string) => void;
  onAddGame: () => void;
  onToggle: () => void;
  onStartEngine: () => void;
}

export function Sidebar(props: Props) {
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-mark" aria-hidden="true" />
        custom-macros
      </div>

      <nav className="nav" aria-label="Jogos">
        <div className="nav-label">Jogos</div>
        {props.entries.map((e) => {
          const name = e.profile?.name ?? e.file;
          const inUse = !!e.profile && props.status?.enabled && props.status.active_profile === e.profile.name;
          const broken = !!e.error || e.validation?.ok === false;
          return (
            <button
              key={e.file}
              type="button"
              className={`nav-item${props.selected === e.file ? " selected" : ""}`}
              aria-current={props.selected === e.file ? "page" : undefined}
              onClick={() => props.onSelect(e.file)}
            >
              <span className="nav-text">{name}</span>
              {broken && <span className="nav-warn" title="Este arquivo tem um erro">!</span>}
              {inUse && <span className="in-use-dot" title="Em uso agora" />}
            </button>
          );
        })}
        <button type="button" className="nav-item add" onClick={props.onAddGame}>
          <PlusIcon /> Adicionar jogo
        </button>
      </nav>

      <EngineStatusCard status={props.status} onToggle={props.onToggle} onStart={props.onStartEngine} />
    </aside>
  );
}

function EngineStatusCard(props: { status: EngineStatus | null | undefined; onToggle: () => void; onStart: () => void }) {
  const s = props.status;
  if (s === undefined) return <div className="engine-status muted small">Conectando…</div>;
  if (s === null) {
    return (
      <div className="engine-status">
        <div className="engine-row">
          <span className="status-dot off" />
          <span className="engine-title">Macros paradas</span>
        </div>
        <p className="engine-detail">O motor não está rodando.</p>
        <button type="button" className="button primary small full" onClick={props.onStart}>
          Iniciar
        </button>
      </div>
    );
  }
  return (
    <div className="engine-status">
      <div className="engine-row">
        <span className={`status-dot ${!s.enabled ? "off" : s.active_profile ? "on" : "idle"}`} />
        <span className="engine-title">{s.enabled ? "Macros ligadas" : "Macros desligadas"}</span>
        <Switch checked={s.enabled} onChange={props.onToggle} label="Ligar ou desligar as macros" />
      </div>
      <p className="engine-detail">
        {!s.enabled
          ? "Nenhum atalho funciona agora."
          : s.active_profile
            ? `Em uso: ${s.active_profile}`
            : "Aguardando um jogo abrir."}
      </p>
      <p className="engine-shortcut">
        <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>F12</kbd> liga e desliga
      </p>
    </div>
  );
}
