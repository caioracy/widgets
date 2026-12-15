// Conversão entre eventos do navegador e os nomes de tecla/botão usados nos perfis.

const CODE_MAP: Record<string, string> = {
  Space: "space",
  Enter: "enter",
  NumpadEnter: "enter",
  Escape: "esc",
  Tab: "tab",
  Backspace: "backspace",
  ShiftLeft: "shift",
  ShiftRight: "rshift",
  ControlLeft: "ctrl",
  ControlRight: "rctrl",
  AltLeft: "alt",
  AltRight: "ralt",
  CapsLock: "capslock",
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Insert: "insert",
  Delete: "delete",
  Home: "home",
  End: "end",
  PageUp: "pageup",
  PageDown: "pagedown",
};

/** `KeyboardEvent.code` → nome do perfil, ou `null` se o motor não suporta a tecla. */
export function keyFromCode(code: string): string | null {
  if (CODE_MAP[code]) return CODE_MAP[code];
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1].toLowerCase();
  m = /^Digit(\d)$/.exec(code);
  if (m) return m[1];
  m = /^F(\d{1,2})$/.exec(code);
  if (m && +m[1] >= 1 && +m[1] <= 24) return `f${m[1]}`;
  m = /^Numpad(\d)$/.exec(code);
  if (m) return `num${m[1]}`;
  return null;
}

const MOUSE = ["mouse_left", "mouse_middle", "mouse_right", "mouse_x1", "mouse_x2"];

/** `MouseEvent.button` → nome do perfil. */
export function mouseFromButton(button: number): string | null {
  return MOUSE[button] ?? null;
}

export const isMouse = (name: string) => name.startsWith("mouse_");

const LABELS: Record<string, string> = {
  mouse_left: "Clique esquerdo",
  mouse_right: "Clique direito",
  mouse_middle: "Botão do meio",
  mouse_x1: "Lateral de trás",
  mouse_x2: "Lateral da frente",
  space: "Espaço",
  enter: "Enter",
  esc: "Esc",
  tab: "Tab",
  backspace: "Backspace",
  shift: "Shift esq.",
  rshift: "Shift dir.",
  ctrl: "Ctrl esq.",
  rctrl: "Ctrl dir.",
  alt: "Alt esq.",
  ralt: "Alt dir.",
  capslock: "Caps Lock",
  up: "↑",
  down: "↓",
  left: "←",
  right: "→",
  insert: "Insert",
  delete: "Delete",
  home: "Home",
  end: "End",
  pageup: "Page Up",
  pagedown: "Page Down",
};

export function inputLabel(name: string | null | undefined): string {
  if (!name) return "—";
  if (LABELS[name]) return LABELS[name];
  if (/^num\d$/.test(name)) return `Num ${name.slice(3)}`;
  return name.toUpperCase();
}
