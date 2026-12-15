import { useState } from "react";
import type { Profile } from "../types";
import { ChoiceCard, Dialog } from "./ui";
import { WindowPicker } from "./WindowPicker";

export function GameSettingsDialog(props: {
  profile: Profile;
  onSave: (p: Profile) => Promise<string | null>;
  onDelete: () => void;
  onClose: () => void;
}) {
  const [p, setP] = useState<Profile>(() => structuredClone(props.profile));
  const [addingProgram, setAddingProgram] = useState(false);
  const [advanced, setAdvanced] = useState(props.profile.press_ms !== 15);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const set = (patch: Partial<Profile>) => {
    setError(null);
    setP((old) => ({ ...old, ...patch }));
  };

  const save = async () => {
    setSaving(true);
    const err = await props.onSave({
      ...p,
      name: p.name.trim(),
      anticheat: p.anticheat?.trim() || null,
      notes: p.notes?.trim() || null,
    });
    setSaving(false);
    if (err) setError(err);
  };

  if (addingProgram) {
    return (
      <Dialog
        title="Adicionar programa"
        description="Escolha outra janela que também deve ativar este jogo (por exemplo, o launcher)."
        onClose={() => setAddingProgram(false)}
        footer={
          <button type="button" className="button ghost" onClick={() => setAddingProgram(false)}>
            Voltar
          </button>
        }
      >
        <WindowPicker
          selected={null}
          exclude={p.processes}
          onSelect={(w) => {
            set({ processes: [...p.processes, w.process] });
            setAddingProgram(false);
          }}
        />
      </Dialog>
    );
  }

  return (
    <Dialog
      title="Configurações do jogo"
      onClose={props.onClose}
      footer={
        <>
          <button type="button" className="button ghost danger" onClick={props.onDelete}>
            Excluir jogo
          </button>
          <span className="toolbar-spacer" />
          <button type="button" className="button ghost" onClick={props.onClose}>
            Cancelar
          </button>
          <button
            type="button"
            className="button primary"
            disabled={saving || !p.name.trim() || !p.processes.length}
            onClick={save}
          >
            Salvar
          </button>
        </>
      }
    >
      <div className="form-section">
        <label className="form-label" htmlFor="name">
          Nome
        </label>
        <input id="name" className="input" value={p.name} onChange={(e) => set({ name: e.target.value })} />
      </div>

      <div className="form-section">
        <h3 className="form-label">Programas</h3>
        <ul className="program-list">
          {p.processes.map((proc) => (
            <li key={proc}>
              <span className="mono">{proc}</span>
              <button
                type="button"
                className="link"
                disabled={p.processes.length === 1}
                onClick={() => set({ processes: p.processes.filter((x) => x !== proc) })}
              >
                Remover
              </button>
            </li>
          ))}
        </ul>
        <button type="button" className="link" onClick={() => setAddingProgram(true)}>
          Adicionar programa
        </button>
      </div>

      <div className="form-section">
        <h3 className="form-label">Regras do jogo</h3>
        <div className="choices" role="radiogroup">
          <ChoiceCard
            selected={p.max_risk === "green"}
            title="Só trocas simples"
            badge={<span className="tag">Recomendado</span>}
            description="Cada botão vira uma tecla. Nada é automatizado."
            onSelect={() => set({ max_risk: "green" })}
          />
          <ChoiceCard
            selected={p.max_risk === "yellow"}
            title="Trocas e sequências"
            description="Escolha apenas se as regras do jogo permitem macros."
            onSelect={() => set({ max_risk: "yellow" })}
          />
        </div>
      </div>

      <div className="form-section">
        <label className="form-label" htmlFor="notes">
          Notas <span className="optional">opcional</span>
        </label>
        <textarea
          id="notes"
          className="input"
          rows={3}
          value={p.notes ?? ""}
          placeholder="O que as regras dizem, respostas do suporte…"
          onChange={(e) => set({ notes: e.target.value })}
        />
      </div>

      <button type="button" className="disclosure" aria-expanded={advanced} onClick={() => setAdvanced((a) => !a)}>
        <span className="chevron" /> Avançado
      </button>
      {advanced && (
        <div className="advanced">
          <div className="form-section">
            <label className="form-label" htmlFor="anticheat">
              Anti-cheat <span className="optional">opcional</span>
            </label>
            <input
              id="anticheat"
              className="input"
              value={p.anticheat ?? ""}
              placeholder="Ex.: comportamental, kernel"
              onChange={(e) => set({ anticheat: e.target.value })}
            />
          </div>
          <div className="form-section">
            <label className="form-label" htmlFor="press">
              Duração de cada toque
            </label>
            <span className="inline-field">
              <input
                id="press"
                className="input number"
                type="number"
                min={1}
                max={500}
                value={p.press_ms}
                onChange={(e) => set({ press_ms: Math.min(500, Math.max(1, Math.round(+e.target.value || 1))) })}
              />
              <span className="muted">ms</span>
            </span>
            <p className="field-hint">Quanto tempo cada tecla ou clique fica apertado. 15 ms serve para a maioria dos jogos.</p>
          </div>
        </div>
      )}

      {error && <p className="form-status error">{error}</p>}
    </Dialog>
  );
}
