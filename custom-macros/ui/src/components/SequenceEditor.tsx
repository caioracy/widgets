import { useEffect, useRef, useState } from "react";
import { stepDuration, stepKind, type Step, type StepKind } from "../types";
import { inputLabel, isMouse, keyFromCode, mouseFromButton } from "../keys";
import { InputButton, Modal } from "./common";

const MAX_STEPS = 200;
const MAX_WAIT = 10_000;

const KIND_LABEL: Record<StepKind, string> = {
  tap: "Tecla",
  down: "Segurar",
  up: "Soltar",
  click: "Clique",
  wait: "Esperar",
};

interface Props {
  steps: Step[];
  pressMs: number;
  onChange: (steps: Step[]) => void;
  /** Captura de posição no jogo (via motor). `null` se o motor não estiver rodando. */
  onPick: (() => Promise<{ x: number; y: number } | null>) | null;
}

export function SequenceEditor({ steps, pressMs, onChange, onPick }: Props) {
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  const [dragOver, setDragOver] = useState<number | null>(null);
  const [recording, setRecording] = useState(false);

  const update = (i: number, s: Step) => onChange(steps.map((old, j) => (j === i ? s : old)));
  const remove = (i: number) => onChange(steps.filter((_, j) => j !== i));
  const move = (from: number, to: number) => {
    if (to < 0 || to >= steps.length || from === to) return;
    const next = [...steps];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    onChange(next);
  };
  const add = (s: Step) => steps.length < MAX_STEPS && onChange([...steps, s]);

  return (
    <div className="sequence">
      <Timeline steps={steps} pressMs={pressMs} />

      <ol className="steps">
        {steps.map((s, i) => (
          <li
            key={i}
            className={`step ${dragOver === i && dragFrom !== null && dragFrom !== i ? "drop-target" : ""}`}
            draggable
            onDragStart={(e) => {
              setDragFrom(i);
              e.dataTransfer.effectAllowed = "move";
            }}
            onDragOver={(e) => {
              e.preventDefault();
              setDragOver(i);
            }}
            onDrop={(e) => {
              e.preventDefault();
              if (dragFrom !== null) move(dragFrom, i);
              setDragFrom(null);
              setDragOver(null);
            }}
            onDragEnd={() => {
              setDragFrom(null);
              setDragOver(null);
            }}
          >
            <span className="drag-handle" title="Arraste para reordenar">⋮⋮</span>
            <span className="step-index">{i + 1}</span>
            <select
              className="step-kind"
              value={stepKind(s)}
              onChange={(e) => update(i, convertStep(s, e.target.value as StepKind))}
            >
              {(Object.keys(KIND_LABEL) as StepKind[]).map((k) => (
                <option key={k} value={k}>
                  {KIND_LABEL[k]}
                </option>
              ))}
            </select>
            <StepValue step={s} onChange={(n) => update(i, n)} onPick={onPick} />
            <span className="step-actions">
              <button type="button" className="icon-btn" title="Subir" disabled={i === 0} onClick={() => move(i, i - 1)}>
                ↑
              </button>
              <button
                type="button"
                className="icon-btn"
                title="Descer"
                disabled={i === steps.length - 1}
                onClick={() => move(i, i + 1)}
              >
                ↓
              </button>
              <button type="button" className="icon-btn danger" title="Remover passo" onClick={() => remove(i)}>
                ✕
              </button>
            </span>
          </li>
        ))}
      </ol>

      <div className="step-add">
        <button type="button" className="btn small" onClick={() => add({ tap: "space" })}>
          + Tecla
        </button>
        <button type="button" className="btn small" onClick={() => add({ click: "mouse_left" })}>
          + Clique
        </button>
        <button type="button" className="btn small" onClick={() => add({ wait: 100 })}>
          + Espera
        </button>
        <button type="button" className="btn small record" onClick={() => setRecording(true)}>
          <span className="rec-dot" /> Gravar
        </button>
        {steps.length >= MAX_STEPS && <span className="muted">Máximo de {MAX_STEPS} passos.</span>}
      </div>

      {recording && (
        <Recorder
          onCancel={() => setRecording(false)}
          onDone={(recorded, replace) => {
            setRecording(false);
            if (recorded.length) onChange((replace ? recorded : [...steps, ...recorded]).slice(0, MAX_STEPS));
          }}
        />
      )}
    </div>
  );
}

function StepValue({ step, onChange, onPick }: { step: Step; onChange: (s: Step) => void; onPick: Props["onPick"] }) {
  const [picking, setPicking] = useState(false);
  if ("tap" in step) return <InputButton value={step.tap} onChange={(v) => onChange({ tap: v })} />;
  if ("down" in step) return <InputButton value={step.down} onChange={(v) => onChange({ down: v })} />;
  if ("up" in step) return <InputButton value={step.up} onChange={(v) => onChange({ up: v })} />;
  if ("wait" in step)
    return (
      <label className="wait-input">
        <input
          type="number"
          min={0}
          max={MAX_WAIT}
          step={10}
          value={step.wait}
          onChange={(e) => onChange({ wait: clamp(Math.round(+e.target.value || 0), 0, MAX_WAIT) })}
        />
        ms
      </label>
    );

  const at = step.at ?? null;
  return (
    <span className="click-value">
      <InputButton mouseOnly value={step.click} onChange={(v) => onChange({ click: v, at })} />
      <span className={`position ${at ? "set" : ""}`} title="Posição em relação à área da janela do jogo">
        {at ? `x ${(at[0] * 100).toFixed(1)}% · y ${(at[1] * 100).toFixed(1)}%` : "onde o cursor estiver"}
      </span>
      <button
        type="button"
        className="btn small ghost"
        disabled={!onPick || picking}
        title={onPick ? "Aponte o ponto na janela do jogo" : "Inicie o motor para capturar posições"}
        onClick={async () => {
          if (!onPick) return;
          setPicking(true);
          try {
            const r = await onPick();
            if (r) onChange({ click: step.click, at: [r.x, r.y] });
          } finally {
            setPicking(false);
          }
        }}
      >
        ⌖ Capturar no jogo
      </button>
      {at && (
        <button type="button" className="icon-btn" title="Remover posição" onClick={() => onChange({ click: step.click })}>
          ✕
        </button>
      )}
    </span>
  );
}

function convertStep(s: Step, kind: StepKind): Step {
  const current = stepKind(s);
  if (current === kind) return s;
  // Reaproveita a tecla/botão atual quando faz sentido.
  const input =
    "tap" in s ? s.tap : "down" in s ? s.down : "up" in s ? s.up : "click" in s ? s.click : "space";
  switch (kind) {
    case "tap":
      return { tap: input };
    case "down":
      return { down: input };
    case "up":
      return { up: input };
    case "click":
      return { click: isMouse(input) ? input : "mouse_left" };
    case "wait":
      return { wait: 100 };
  }
}

/** Barra proporcional ao tempo de cada passo. */
function Timeline({ steps, pressMs }: { steps: Step[]; pressMs: number }) {
  const total = steps.reduce((acc, s) => acc + stepDuration(s, pressMs), 0);
  return (
    <div className="timeline">
      <div className="timeline-bar">
        {steps.map((s, i) => {
          const d = stepDuration(s, pressMs);
          const kind = stepKind(s);
          const label =
            kind === "wait"
              ? `${(s as { wait: number }).wait} ms`
              : inputLabel("tap" in s ? s.tap : "down" in s ? s.down : "up" in s ? s.up : (s as { click: string }).click);
          return (
            <div
              key={i}
              className={`seg seg-${kind}`}
              style={{ flexGrow: Math.max(d, 1), minWidth: d === 0 ? 4 : 18 }}
              title={`${i + 1}. ${KIND_LABEL[kind]} ${label} (${d} ms)`}
            >
              {d > 0 && <span>{kind === "wait" ? "" : label}</span>}
            </div>
          );
        })}
        {steps.length === 0 && <div className="seg-empty">Sequência vazia</div>}
      </div>
      <div className="timeline-total">≈ {total} ms</div>
    </div>
  );
}

// ---------- Gravador ----------

interface RecEvent {
  name: string;
  down: boolean;
  t: number;
}

/** Converte eventos gravados em passos: aperta+solta seguidos viram "Tecla"/"Clique". */
export function eventsToSteps(events: RecEvent[]): Step[] {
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

function Recorder(props: { onCancel: () => void; onDone: (steps: Step[], replace: boolean) => void }) {
  const [events, setEvents] = useState<RecEvent[]>([]);
  const held = useRef(new Set<string>());
  const zone = useRef<HTMLDivElement>(null);

  const push = (name: string, down: boolean) => {
    // Ignora "soltar" de algo que começou antes da gravação e repetições automáticas.
    if (down) {
      if (held.current.has(name)) return;
      held.current.add(name);
    } else if (!held.current.delete(name)) {
      return;
    }
    setEvents((ev) => [...ev, { name, down, t: performance.now() }]);
  };

  useEffect(() => {
    zone.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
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
    <Modal
      wide
      title="Gravar sequência"
      footer={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancelar
          </button>
          <button type="button" className="btn" disabled={!steps.length} onClick={() => setEvents([])}>
            Recomeçar
          </button>
          <button type="button" className="btn" disabled={!steps.length} onClick={() => props.onDone(steps, false)}>
            Adicionar ao fim
          </button>
          <button type="button" className="btn primary" disabled={!steps.length} onClick={() => props.onDone(steps, true)}>
            Substituir sequência
          </button>
        </>
      }
    >
      <p className="muted">
        Faça a sequência no teclado ou clicando na área abaixo. Os tempos entre as ações viram esperas. Cliques
        gravados acontecem onde o cursor estiver; use "Capturar no jogo" depois para fixar uma posição.
      </p>
      <div
        ref={zone}
        tabIndex={-1}
        className="capture-zone recording"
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
        <span className="rec-dot big" />
        <span>{events.length ? `${steps.length} passo(s) gravado(s)` : "Gravando… aperte teclas ou clique aqui"}</span>
      </div>
      {steps.length > 0 && (
        <div className="rec-preview">
          {steps.map((s, i) => (
            <span key={i} className={`chip chip-${stepKind(s)}`}>
              {"wait" in s ? `${s.wait} ms` : `${KIND_LABEL[stepKind(s)]} ${inputLabel("tap" in s ? s.tap : "down" in s ? s.down : "up" in s ? s.up : s.click)}`}
            </span>
          ))}
        </div>
      )}
    </Modal>
  );
}

function clamp(v: number, min: number, max: number) {
  return Math.min(max, Math.max(min, v));
}
