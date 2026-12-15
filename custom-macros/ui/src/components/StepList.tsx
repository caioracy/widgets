import { useEffect, useRef, useState } from "react";
import type { Step } from "../types";
import { durationText, pct, stepText } from "../format";
import { isMouse, keyFromCode, mouseFromButton } from "../keys";
import { KeyCapture, PlusIcon } from "./ui";

const MAX_STEPS = 200;
const MAX_WAIT = 10_000;

interface Props {
  steps: Step[];
  pressMs: number;
  onChange: (steps: Step[]) => void;
  /** Fixar posição na janela do jogo; `null` se o motor não estiver rodando. */
  onPick: (() => Promise<{ x: number; y: number } | null>) | null;
}

export function StepList({ steps, pressMs, onChange, onPick }: Props) {
  const [recording, setRecording] = useState(false);
  const [dragFrom, setDragFrom] = useState<number | null>(null);

  if (recording) {
    return (
      <Recorder
        onCancel={() => setRecording(false)}
        onDone={(rec) => {
          setRecording(false);
          onChange(rec);
        }}
      />
    );
  }

  const update = (i: number, s: Step) => onChange(steps.map((old, j) => (j === i ? s : old)));
  const add = (s: Step) => steps.length < MAX_STEPS && onChange([...steps, s]);
  const move = (from: number, to: number) => {
    if (from === to) return;
    const next = [...steps];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    onChange(next);
  };

  return (
    <div className="steps">
      {steps.length === 0 ? (
        <div className="steps-empty">
          Grave a sequência fazendo ela uma vez, ou adicione os passos um a um.
        </div>
      ) : (
        <ol className="step-list">
          {steps.map((s, i) => (
            <li
              key={i}
              className={`step${dragFrom === i ? " dragging" : ""}`}
              draggable
              onDragStart={() => setDragFrom(i)}
              onDragOver={(e) => e.preventDefault()}
              onDrop={() => dragFrom !== null && move(dragFrom, i)}
              onDragEnd={() => setDragFrom(null)}
            >
              <span className="step-grip" aria-hidden="true" title="Arraste para mudar a ordem">
                ⠿
              </span>
              <StepEditor step={s} onChange={(n) => update(i, n)} onPick={onPick} />
              <button
                type="button"
                className="icon-button subtle"
                aria-label={`Remover passo: ${stepText(s)}`}
                onClick={() => onChange(steps.filter((_, j) => j !== i))}
              >
                ✕
              </button>
            </li>
          ))}
        </ol>
      )}

      <div className="steps-toolbar">
        <button type="button" className="button ghost small" onClick={() => add({ tap: "space" })}>
          <PlusIcon /> Tecla
        </button>
        <button type="button" className="button ghost small" onClick={() => add({ click: "mouse_left" })}>
          <PlusIcon /> Clique
        </button>
        <button type="button" className="button ghost small" onClick={() => add({ wait: 100 })}>
          <PlusIcon /> Espera
        </button>
        <span className="toolbar-spacer" />
        {steps.length > 0 && <span className="muted small">Duração: {durationText(steps, pressMs)}</span>}
        <button type="button" className="button small" onClick={() => setRecording(true)}>
          <span className="rec-dot" /> Gravar
        </button>
      </div>
    </div>
  );
}

function StepEditor({ step, onChange, onPick }: { step: Step; onChange: (s: Step) => void; onPick: Props["onPick"] }) {
  const [picking, setPicking] = useState(false);

  if ("wait" in step) {
    return (
      <span className="step-body">
        <span className="step-verb">Esperar</span>
        <input
          className="input number"
          type="number"
          min={0}
          max={MAX_WAIT}
          step={10}
          value={step.wait}
          aria-label="Milissegundos"
          onChange={(e) => onChange({ wait: Math.min(MAX_WAIT, Math.max(0, Math.round(+e.target.value || 0))) })}
        />
        <span className="muted">ms</span>
      </span>
    );
  }

  if ("click" in step) {
    const at = step.at ?? null;
    const pick = async () => {
      if (!onPick) return;
      setPicking(true);
      try {
        const r = await onPick();
        if (r) onChange({ click: step.click, at: [r.x, r.y] });
      } finally {
        setPicking(false);
      }
    };
    return (
      <span className="step-body">
        <span className="step-verb">Clicar</span>
        <KeyCapture mouseOnly value={step.click} onChange={(v) => onChange({ click: v, at })} />
        {at ? (
          <span className="step-detail">
            em {pct(at[0])}, {pct(at[1])} da janela
            <button type="button" className="link" disabled={!onPick || picking} onClick={pick}>
              Mudar
            </button>
            <button type="button" className="link" onClick={() => onChange({ click: step.click })}>
              Remover
            </button>
          </span>
        ) : (
          <span className="step-detail">
            onde o cursor estiver
            <button
              type="button"
              className="link"
              disabled={!onPick || picking}
              title={onPick ? undefined : "Inicie o motor para escolher um ponto"}
              onClick={pick}
            >
              Fixar posição
            </button>
          </span>
        )}
      </span>
    );
  }

  const kind = "tap" in step ? "tap" : "down" in step ? "down" : "up";
  const value = "tap" in step ? step.tap : "down" in step ? step.down : step.up;
  const make = (k: string, v: string): Step => (k === "down" ? { down: v } : k === "up" ? { up: v } : { tap: v });
  return (
    <span className="step-body">
      <select
        className="step-verb select"
        value={kind}
        aria-label="Ação"
        onChange={(e) => onChange(make(e.target.value, value))}
      >
        <option value="tap">Apertar</option>
        <option value="down">Segurar</option>
        <option value="up">Soltar</option>
      </select>
      <KeyCapture value={value} onChange={(v) => onChange(make(kind, v))} />
    </span>
  );
}

// ---------- Gravador ----------

interface RecEvent {
  name: string;
  down: boolean;
  t: number;
}

/** Aperta+solta seguidos viram um passo; o tempo entre ações vira espera. */
function eventsToSteps(events: RecEvent[]): Step[] {
  const steps: Step[] = [];
  let last = events[0]?.t ?? 0;
  for (let i = 0; i < events.length; i++) {
    const e = events[i];
    const gap = Math.round((e.t - last) / 5) * 5;
    if (i > 0 && gap >= 10) steps.push({ wait: Math.min(gap, MAX_WAIT) });
    const next = events[i + 1];
    if (e.down && next && !next.down && next.name === e.name) {
      steps.push(isMouse(e.name) ? { click: e.name } : { tap: e.name });
      last = next.t;
      i++;
      continue;
    }
    steps.push(e.down ? { down: e.name } : { up: e.name });
    last = e.t;
  }
  return steps.slice(0, MAX_STEPS);
}

function Recorder(props: { onCancel: () => void; onDone: (steps: Step[]) => void }) {
  const [events, setEvents] = useState<RecEvent[]>([]);
  const held = useRef(new Set<string>());

  const push = (name: string, down: boolean) => {
    if (down) {
      if (held.current.has(name)) return; // repetição automática
      held.current.add(name);
    } else if (!held.current.delete(name)) {
      return; // soltou algo apertado antes da gravação
    }
    setEvents((ev) => [...ev, { name, down, t: performance.now() }]);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      const name = keyFromCode(e.code);
      if (name) push(name, e.type === "keydown");
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
    };
  }, []);

  const steps = eventsToSteps(events);
  return (
    <div className="recorder">
      <div
        className="rec-zone"
        onMouseDown={(e) => {
          e.preventDefault();
          const n = mouseFromButton(e.button);
          if (n) push(n, true);
        }}
        onMouseUp={(e) => {
          const n = mouseFromButton(e.button);
          if (n) push(n, false);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        <span className="rec-dot live" />
        <span>
          <strong>Gravando.</strong> Faça a sequência no teclado ou clicando nesta área. As pausas viram esperas.
        </span>
      </div>
      {steps.length > 0 && (
        <ol className="rec-preview">
          {steps.map((s, i) => (
            <li key={i}>{stepText(s)}</li>
          ))}
        </ol>
      )}
      <div className="steps-toolbar">
        <span className="muted small">
          {steps.length ? `${steps.length} ${steps.length === 1 ? "passo" : "passos"}` : "Nada gravado ainda"}
        </span>
        <span className="toolbar-spacer" />
        <button type="button" className="button ghost small" onClick={props.onCancel}>
          Cancelar
        </button>
        <button type="button" className="button small" disabled={!steps.length} onClick={() => setEvents([])}>
          Recomeçar
        </button>
        <button type="button" className="button primary small" disabled={!steps.length} onClick={() => props.onDone(steps)}>
          Usar gravação
        </button>
      </div>
    </div>
  );
}
