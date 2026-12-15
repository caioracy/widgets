import type { EngineStatus, Profile } from "../types";
import { bindSummary, bindTitle, isBlocked, RULES_TEXT } from "../format";
import { ArrowIcon, Keycap, Menu, PlusIcon, Switch } from "./ui";

interface Props {
  profile: Profile;
  status: EngineStatus | null | undefined;
  onOpenShortcut: (index: number | null) => void;
  onToggleShortcut: (index: number, enabled: boolean) => void;
  onOpenSettings: () => void;
  onDelete: () => void;
  onOpenFolder: () => void;
}

export function GamePage({ profile: p, status, ...props }: Props) {
  const inUse = !!status?.enabled && status.active_profile === p.name;
  const rules = p.max_risk === "yellow" ? "yellow" : "green";

  return (
    <div className="page">
      <header className="page-header">
        <div className="page-heading">
          <h1>{p.name}</h1>
          <p className="page-meta">
            {inUse && <span className="status-pill">Em uso agora</span>}
            <span>{p.processes.join(", ")}</span>
            <span aria-hidden="true">·</span>
            <button type="button" className="link quiet" onClick={props.onOpenSettings}>
              {RULES_TEXT[rules]}
            </button>
          </p>
        </div>
        <div className="page-actions">
          <button type="button" className="button primary" onClick={() => props.onOpenShortcut(null)}>
            <PlusIcon /> Novo atalho
          </button>
          <Menu
            items={[
              { label: "Configurações do jogo", onClick: props.onOpenSettings },
              { label: "Abrir pasta de perfis", onClick: props.onOpenFolder },
              { label: "Excluir jogo", onClick: props.onDelete, danger: true },
            ]}
          />
        </div>
      </header>

      {p.bind.length === 0 ? (
        <div className="empty-state">
          <h2>Nenhum atalho ainda</h2>
          <p>
            Um bom começo: fazer o botão lateral do mouse funcionar como a tecla de interação do jogo.
          </p>
          <button type="button" className="button primary" onClick={() => props.onOpenShortcut(null)}>
            <PlusIcon /> Criar atalho
          </button>
        </div>
      ) : (
        <ul className="shortcut-list">
          {p.bind.map((b, i) => {
            const blocked = isBlocked(b, p);
            return (
              <li key={i}>
                <div
                  role="button"
                  tabIndex={0}
                  className={`shortcut${b.enabled ? "" : " off"}`}
                  onClick={() => props.onOpenShortcut(i)}
                  onKeyDown={(e) => {
                    if (e.target !== e.currentTarget || (e.key !== "Enter" && e.key !== " ")) return;
                    e.preventDefault();
                    props.onOpenShortcut(i);
                  }}
                >
                  <span className="shortcut-keys">
                    <Keycap name={b.trigger} />
                    <span className="shortcut-arrow">
                      <ArrowIcon />
                    </span>
                    {b.sequence ? (
                      <span className="sequence-chip">Sequência</span>
                    ) : (
                      <Keycap name={b.remap ?? ""} />
                    )}
                  </span>
                  <span className="shortcut-text">
                    <span className="shortcut-title">{bindTitle(b, p.press_ms)}</span>
                    {b.note?.trim() && <span className="shortcut-sub">{bindSummary(b, p.press_ms)}</span>}
                  </span>
                  {blocked && (
                    <span className="blocked" title="As regras deste jogo estão como 'só trocas simples'">
                      Bloqueado pelas regras
                    </span>
                  )}
                  <Switch
                    checked={b.enabled}
                    label={b.enabled ? "Desligar atalho" : "Ligar atalho"}
                    onChange={(v) => props.onToggleShortcut(i, v)}
                  />
                </div>
              </li>
            );
          })}
        </ul>
      )}

      {p.notes?.trim() && (
        <aside className="notes">
          <h3>Notas</h3>
          <p>{p.notes}</p>
        </aside>
      )}
    </div>
  );
}
