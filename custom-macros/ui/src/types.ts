// Espelho dos tipos do macro-core (Rust). Os nomes de campo seguem o formato TOML.

export type Risk = "green" | "yellow" | "red";

export type Step =
  | { tap: string }
  | { down: string }
  | { up: string }
  | { click: string; at?: [number, number] | null }
  | { wait: number };

export type StepKind = "tap" | "down" | "up" | "click" | "wait";

export interface Bind {
  trigger: string;
  remap?: string | null;
  sequence?: Step[] | null;
  note?: string | null;
  enabled: boolean;
}

export interface Profile {
  name: string;
  processes: string[];
  max_risk: Risk;
  anticheat?: string | null;
  notes?: string | null;
  press_ms: number;
  bind: Bind[];
}

export type BindState = "active" | "disabled" | "blocked";

export interface BindStatus {
  label: string;
  risk: Risk;
  state: BindState;
}

export interface Validation {
  ok: boolean;
  error: string | null;
  binds: BindStatus[];
}

export interface ProfileEntry {
  file: string;
  profile: Profile | null;
  error: string | null;
  validation: Validation | null;
}

export interface ProfileList {
  dir: string;
  entries: ProfileEntry[];
}

export interface EngineStatus {
  version: string;
  enabled: boolean;
  active_profile: string | null;
  foreground: string | null;
  profiles_dir: string;
  profile_count: number;
}

export interface OpenWindow {
  title: string;
  process: string;
}

export interface PickResult {
  process: string | null;
  x: number;
  y: number;
}

export function stepKind(s: Step): StepKind {
  if ("tap" in s) return "tap";
  if ("down" in s) return "down";
  if ("up" in s) return "up";
  if ("click" in s) return "click";
  return "wait";
}

/** Duração aproximada de um passo, igual à do motor. */
export function stepDuration(s: Step, pressMs: number): number {
  switch (stepKind(s)) {
    case "tap":
      return pressMs;
    case "click":
      return (s as { at?: unknown }).at ? pressMs * 2 : pressMs;
    case "wait":
      return (s as { wait: number }).wait;
    default:
      return 0;
  }
}

/** Mesmo cálculo de risco do motor: troca 1:1 = verde, sequência = amarelo. */
export function bindRisk(b: Bind): Risk {
  return b.sequence ? "yellow" : "green";
}

export const RISK_ORDER: Record<Risk, number> = { green: 0, yellow: 1, red: 2 };
