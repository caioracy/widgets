import { useEffect, useRef, useState, type ReactNode } from "react";
import { inputLabel, isMouse, keyFromCode, mouseFromButton } from "../keys";

export function Switch(props: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={props.checked}
      aria-label={props.label}
      title={props.label}
      disabled={props.disabled}
      className={`switch${props.checked ? " on" : ""}`}
      onClick={(e) => {
        e.stopPropagation();
        props.onChange(!props.checked);
      }}
    >
      <span className="switch-knob" />
    </button>
  );
}

export function Dialog(props: {
  title: string;
  description?: ReactNode;
  children?: ReactNode;
  footer: ReactNode;
  onClose: () => void;
  size?: "sm" | "md" | "lg";
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props.onClose]);
  return (
    <div className="backdrop">
      <div className={`dialog ${props.size ?? "md"}`} role="dialog" aria-modal="true" aria-label={props.title}>
        <header className="dialog-header">
          <h2>{props.title}</h2>
          {props.description && <p className="dialog-description">{props.description}</p>}
        </header>
        {props.children && <div className="dialog-body">{props.children}</div>}
        <footer className="dialog-footer">{props.footer}</footer>
      </div>
    </div>
  );
}

/** Tecla ou botão do mouse, só para exibir. */
export function Keycap({ name, size }: { name: string; size?: "sm" | "lg" }) {
  return (
    <kbd className={`keycap${size ? ` ${size}` : ""}`}>
      {isMouse(name) && <MouseGlyph button={name} />}
      {inputLabel(name)}
    </kbd>
  );
}

/**
 * Campo que captura a próxima tecla ou botão do mouse, no próprio lugar.
 * Clique para escutar; clique fora para cancelar.
 */
export function KeyCapture(props: {
  value: string;
  onChange: (v: string) => void;
  mouseOnly?: boolean;
  placeholder?: string;
  size?: "lg";
}) {
  const [listening, setListening] = useState(false);
  const [unsupported, setUnsupported] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!listening || props.mouseOnly) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.repeat) return;
      const name = keyFromCode(e.code);
      if (!name) return setUnsupported(true);
      setListening(false);
      props.onChange(name);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [listening, props]);

  useEffect(() => {
    if (!listening) return;
    // Clique fora do campo cancela.
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setListening(false);
    };
    window.addEventListener("mousedown", onDown, true);
    return () => window.removeEventListener("mousedown", onDown, true);
  }, [listening]);

  const hint = props.mouseOnly ? "Clique aqui com o botão desejado" : "Aperte uma tecla ou clique aqui com um botão do mouse";

  return (
    <div className="capture-wrap">
      <button
        ref={ref}
        type="button"
        className={`capture${listening ? " listening" : ""}${props.size ? ` ${props.size}` : ""}${props.value ? "" : " empty"}`}
        onClick={() => {
          if (!listening) {
            setUnsupported(false);
            setListening(true);
          }
        }}
        onMouseDown={(e) => {
          if (!listening) return;
          e.preventDefault();
          const name = mouseFromButton(e.button);
          if (name) {
            setListening(false);
            props.onChange(name);
          }
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        {listening ? (
          <span className="capture-listening">
            <span className="pulse" />
            {hint}
          </span>
        ) : props.value ? (
          <Keycap name={props.value} size={props.size} />
        ) : (
          <span className="capture-placeholder">{props.placeholder ?? "Clique para escolher"}</span>
        )}
      </button>
      {listening && (
        <span className="field-hint">
          {unsupported ? "Essa tecla ainda não é suportada. Tente outra." : "Clique fora para cancelar."}
        </span>
      )}
    </div>
  );
}

export function ChoiceCard(props: {
  selected: boolean;
  title: string;
  description: string;
  onSelect: () => void;
  badge?: ReactNode;
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={props.selected}
      className={`choice${props.selected ? " selected" : ""}`}
      onClick={props.onSelect}
    >
      <span className="choice-radio" />
      <span className="choice-text">
        <span className="choice-title">
          {props.title}
          {props.badge}
        </span>
        <span className="choice-description">{props.description}</span>
      </span>
    </button>
  );
}

export function Menu({ items }: { items: { label: string; onClick: () => void; danger?: boolean }[] }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <div className="menu" ref={ref}>
      <button type="button" className="icon-button" aria-label="Mais opções" onClick={() => setOpen((o) => !o)}>
        <DotsIcon />
      </button>
      {open && (
        <div className="menu-popover" role="menu">
          {items.map((it) => (
            <button
              key={it.label}
              type="button"
              role="menuitem"
              className={it.danger ? "danger" : ""}
              onClick={() => {
                setOpen(false);
                it.onClick();
              }}
            >
              {it.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function DotsIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="3" cy="8" r="1.4" fill="currentColor" />
      <circle cx="8" cy="8" r="1.4" fill="currentColor" />
      <circle cx="13" cy="8" r="1.4" fill="currentColor" />
    </svg>
  );
}

export function PlusIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <path d="M7 2v10M2 7h10" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

export function ArrowIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <path d="M3 8h10M9 4l4 4-4 4" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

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
