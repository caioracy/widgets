import { useState } from "react";
import type { Bind, EngineStatus, PickResult, Profile, Validation } from "../types";
import { BindCard } from "./BindCard";
import { Segmented } from "./common";

interface Props {
  profile: Profile;
  isNew: boolean;
  validation: Validation | null;
  dirty: boolean;
  saving: boolean;
  status: EngineStatus | null | undefined;
  onChange: (p: Profile) => void;
  onSave: () => void;
  onDiscard: () => void;
  onDelete: () => void;
  onPick: () => Promise<PickResult | null>;
}

const TRIGGER_CANDIDATES = ["mouse_x1", "mouse_x2", "f6", "f7", "f8", "f9", "f10"];

export function ProfileEditor(props: Props) {
  const { profile: p, onChange } = props;
  const engineRunning = !!props.status;
  const isActive = props.status?.active_profile === p.name && !props.dirty;
  const set = <K extends keyof Profile>(k: K, v: Profile[K]) => onChange({ ...p, [k]: v });

  const setBind = (i: number, b: Bind) => set("bind", p.bind.map((old, j) => (j === i ? b : old)));
  const addBind = (sequence: boolean) => {
    const used = new Set(p.bind.map((b) => b.trigger));
    const trigger = TRIGGER_CANDIDATES.find((t) => !used.has(t)) ?? "f11";
    const b: Bind = sequence
      ? { trigger, sequence: [{ tap: "space" }], enabled: true }
      : { trigger, remap: "space", enabled: true };
    set("bind", [...p.bind, b]);
  };

  const pickForStep = engineRunning ? () => props.onPick().then((r) => (r ? { x: r.x, y: r.y } : null)) : null;

  return (
    <div className="editor">
      <header className="editor-header">
        <input
          className="title-input"
          value={p.name}
          placeholder="Nome do jogo"
          onChange={(e) => set("name", e.target.value)}
          aria-label="Nome do perfil"
        />
        {isActive && <span className="pill live">● ativo agora</span>}
        {props.dirty && <span className="pill dirty">alterações não salvas</span>}
        <div className="spacer" />
        {props.dirty && !props.isNew && (
          <button type="button" className="btn ghost" onClick={props.onDiscard}>
            Descartar
          </button>
        )}
        {!props.isNew && (
          <button type="button" className="btn ghost danger" onClick={props.onDelete}>
            Excluir
          </button>
        )}
        <button
          type="button"
          className="btn primary"
          disabled={!props.dirty || props.saving || !props.validation?.ok}
          onClick={props.onSave}
          title={props.validation?.ok === false ? "Corrija o erro antes de salvar" : "Ctrl+S"}
        >
          {props.saving ? "Salvando…" : "Salvar"}
        </button>
      </header>

      {props.validation && !props.validation.ok && <div className="banner error">⚠ {props.validation.error}</div>}

      <section className="card">
        <h3>Jogo</h3>
        <div className="field">
          <label>Executáveis</label>
          <ProcessList
            processes={p.processes}
            onChange={(v) => set("processes", v)}
            onPick={engineRunning ? props.onPick : null}
          />
          <p className="hint">O perfil fica ativo quando um destes programas está em primeiro plano.</p>
        </div>

        <div className="field">
          <label>O que as regras deste jogo permitem</label>
          <Segmented
            value={p.max_risk === "yellow" ? "yellow" : "green"}
            onChange={(v) => set("max_risk", v)}
            options={[
              { value: "green", label: <><span className="dot green" /> Só troca 1:1</> },
              { value: "yellow", label: <><span className="dot yellow" /> Permitir sequências</> },
            ]}
          />
          <p className="hint">
            Atalhos acima deste nível ficam bloqueados no motor. Na dúvida, mantenha "Só troca 1:1" e confirme as
            regras com o desenvolvedor do jogo.
          </p>
        </div>

        <div className="field-row">
          <div className="field grow">
            <label htmlFor="anticheat">Anti-cheat</label>
            <input
              id="anticheat"
              value={p.anticheat ?? ""}
              placeholder="Ex.: comportamental (ML), kernel, nenhum…"
              onChange={(e) => set("anticheat", e.target.value || null)}
            />
          </div>
          <div className="field">
            <label htmlFor="press">Tempo de pressionamento</label>
            <label className="wait-input">
              <input
                id="press"
                type="number"
                min={1}
                max={500}
                value={p.press_ms}
                onChange={(e) => set("press_ms", Math.min(500, Math.max(1, Math.round(+e.target.value || 1))))}
              />
              ms
            </label>
          </div>
        </div>

        <div className="field">
          <label htmlFor="notes">Notas</label>
          <textarea
            id="notes"
            rows={3}
            value={p.notes ?? ""}
            placeholder="Regras do jogo, confirmações do suporte, observações…"
            onChange={(e) => set("notes", e.target.value || null)}
          />
        </div>
      </section>

      <section className="binds">
        <div className="section-title">
          <h3>Atalhos</h3>
          <span className="muted">{p.bind.length === 0 ? "nenhum ainda" : `${p.bind.length} atalho(s)`}</span>
          <div className="spacer" />
          <button type="button" className="btn small" onClick={() => addBind(false)}>
            + Troca 1:1
          </button>
          <button type="button" className="btn small" onClick={() => addBind(true)}>
            + Sequência
          </button>
        </div>
        {p.bind.map((b, i) => (
          <BindCard
            key={i}
            index={i}
            bind={b}
            status={props.validation?.binds[i]}
            maxRisk={p.max_risk}
            pressMs={p.press_ms}
            onChange={(nb) => setBind(i, nb)}
            onDelete={() => set("bind", p.bind.filter((_, j) => j !== i))}
            onPick={pickForStep}
          />
        ))}
        {p.bind.length === 0 && (
          <div className="empty-hint">
            Comece com uma <strong>troca 1:1</strong>: por exemplo, o botão lateral do mouse virando a tecla de
            interação do jogo.
          </div>
        )}
      </section>
    </div>
  );
}

function ProcessList(props: {
  processes: string[];
  onChange: (v: string[]) => void;
  onPick: (() => Promise<PickResult | null>) | null;
}) {
  const [text, setText] = useState("");
  const add = (name: string) => {
    const n = name.trim().toLowerCase();
    if (n && !props.processes.includes(n)) props.onChange([...props.processes, n]);
    setText("");
  };
  return (
    <div className="process-list">
      {props.processes.map((p) => (
        <span key={p} className="chip process">
          {p}
          <button type="button" title="Remover" onClick={() => props.onChange(props.processes.filter((x) => x !== p))}>
            ✕
          </button>
        </span>
      ))}
      <input
        value={text}
        placeholder="jogo.exe"
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && add(text)}
        onBlur={() => text && add(text)}
      />
      <button
        type="button"
        className="btn small ghost"
        disabled={!props.onPick}
        title={props.onPick ? "Aponte para a janela do jogo" : "Inicie o motor para detectar pelo jogo"}
        onClick={async () => {
          const r = await props.onPick?.();
          if (r?.process) add(r.process);
        }}
      >
        ⌖ Detectar pelo jogo
      </button>
    </div>
  );
}
