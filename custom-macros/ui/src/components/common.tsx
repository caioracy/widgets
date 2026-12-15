import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Risk } from "../types";
import { inputLabel, isMouse, keyFromCode, mouseFromButton } from "../keys";

const RISK_TEXT: Record<Risk, string> = {
  green: "Verde · troca 1:1",
  yellow: "Amarelo · sequência",
  red: "Vermelho",
};

export function RiskBadge({ risk, compact }: { risk: Risk; compact?: boolean }) {
  return (
    <span className={`risk risk-${risk}`} title={RISK_TEXT[risk]}>
      <span className="risk-dot" />
      {!compact && RISK_TEXT[risk]}
    </span>
  );
}

export function Switch(props: { checked: boolean; onChange: (v: boolean) => void; label?: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={props.checked}
      aria-label={props.label}
      title={props.label}
      disabled={props.disabled}
      className={`switch ${props.checked ? "on" : ""}`}
      onClick={() => props.onChange(!props.checked)}
    >
      <span className="switch-knob" />
    </button>
  );
}

export function Segmented<T extends string>(props: {
  value: T;
  options: { value: T; label: ReactNode; title?: string }[];
  onChange: (v: T) => void;
}) {
  return (
    <div className="segmented" role="radiogroup">
      {props.options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={props.value === o.value}
          title={o.title}
          className={props.value === o.value ? "active" : ""}
          onClick={() => props.onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Modal(props: { title: string; children: ReactNode; footer?: ReactNode; onClose?: () => void; wide?: boolean }) {
  useEffect(() => {
    if (!props.onClose) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose?.();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props.onClose]);
  return (
    <div className="modal-backdrop">
      <div className={`modal ${props.wide ? "wide" : ""}`} role="dialog" aria-modal="true" aria-label={props.title}>
        <h2>{props.title}</h2>
        <div className="modal-body">{props.children}</div>
        {props.footer && <div className="modal-footer">{props.footer}</div>}
      </div>
    </div>
  );
}

/** Espera a próxima tecla ou botão do mouse. `mouseOnly` ignora o teclado. */
export function CaptureModal(props: { mouseOnly?: boolean; onCapture: (name: string) => void; onCancel: () => void }) {
  const [unsupported, setUnsupported] = useState<string | null>(null);
  const zone = useRef<HTMLDivElement>(null);

  useEffect(() => {
    zone.current?.focus();
    if (props.mouseOnly) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      const name = keyFromCode(e.code);
      if (name) props.onCapture(name);
      else setUnsupported(e.code || e.key);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [props]);

  return (
    <Modal
      title={props.mouseOnly ? "Aperte um botão do mouse" : "Aperte uma tecla ou botão do mouse"}
      footer={
        <button type="button" className="btn" onClick={props.onCancel}>
          Cancelar
        </button>
      }
    >
      <div
        ref={zone}
        tabIndex={-1}
        className="capture-zone"
        onMouseDown={(e) => {
          e.preventDefault();
          const name = mouseFromButton(e.button);
          if (name) props.onCapture(name);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        <div className="capture-pulse" />
        <p>
          {props.mouseOnly
            ? "Clique nesta área com o botão desejado."
            : "Aperte a tecla, ou clique nesta área com o botão do mouse (inclusive os laterais)."}
        </p>
        {unsupported && <p className="warn-text">A tecla "{unsupported}" ainda não é suportada pelo motor.</p>}
      </div>
    </Modal>
  );
}

/** Mostra uma tecla/botão; ao clicar, abre a captura. */
export function InputButton(props: { value: string; onChange: (v: string) => void; mouseOnly?: boolean; title?: string }) {
  const [capturing, setCapturing] = useState(false);
  return (
    <>
      <button
        type="button"
        className={`keycap ${isMouse(props.value) ? "mouse" : ""}`}
        title={props.title ?? "Clique para trocar"}
        onClick={() => setCapturing(true)}
      >
        {isMouse(props.value) && <MouseGlyph button={props.value} />}
        {inputLabel(props.value)}
      </button>
      {capturing && (
        <CaptureModal
          mouseOnly={props.mouseOnly}
          onCancel={() => setCapturing(false)}
          onCapture={(name) => {
            setCapturing(false);
            props.onChange(name);
          }}
        />
      )}
    </>
  );
}

/** Desenho simples de um mouse com o botão em destaque. */
function MouseGlyph({ button }: { button: string }) {
  const hl = "var(--accent)";
  return (
    <svg className="mouse-glyph" viewBox="0 0 16 22" aria-hidden="true">
      <rect x="1" y="1" width="14" height="20" rx="7" fill="none" stroke="currentColor" strokeWidth="1.4" />
      <line x1="8" y1="1" x2="8" y2="9" stroke="currentColor" strokeWidth="1.2" />
      {button === "mouse_left" && <path d="M8 1.6 A6.4 6.4 0 0 0 1.7 8 V9 H8 Z" fill={hl} />}
      {button === "mouse_right" && <path d="M8 1.6 A6.4 6.4 0 0 1 14.3 8 V9 H8 Z" fill={hl} />}
      {button === "mouse_middle" && <rect x="6.6" y="3.5" width="2.8" height="4" rx="1.4" fill={hl} />}
      {button === "mouse_x1" && <rect x="0" y="12" width="3" height="3.5" rx="1" fill={hl} />}
      {button === "mouse_x2" && <rect x="0" y="7.5" width="3" height="3.5" rx="1" fill={hl} />}
    </svg>
  );
}
