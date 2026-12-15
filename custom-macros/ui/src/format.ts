// Textos legíveis para atalhos e passos (a interface fala em frases, não em campos).

import { inputLabel } from "./keys";
import { bindRisk, RISK_ORDER, stepDuration, type Bind, type Profile, type Step } from "./types";

export function stepText(s: Step): string {
  if ("tap" in s) return `Apertar ${inputLabel(s.tap)}`;
  if ("down" in s) return `Segurar ${inputLabel(s.down)}`;
  if ("up" in s) return `Soltar ${inputLabel(s.up)}`;
  if ("wait" in s) return `Esperar ${s.wait} ms`;
  const where = s.at ? ` em ${pct(s.at[0])}, ${pct(s.at[1])}` : "";
  return `${inputLabel(s.click)}${where}`;
}

export function pct(v: number): string {
  return `${Math.round(v * 1000) / 10}%`;
}

export function durationText(steps: Step[], pressMs: number): string {
  const ms = steps.reduce((acc, s) => acc + stepDuration(s, pressMs), 0);
  return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toLocaleString("pt-BR", { maximumFractionDigits: 2 })} s`;
}

/** Descrição curta do que o atalho faz. */
export function bindSummary(b: Bind, pressMs: number): string {
  if (b.sequence) {
    const n = b.sequence.length;
    return `${n} ${n === 1 ? "passo" : "passos"} · ${durationText(b.sequence, pressMs)}`;
  }
  return `Vira ${inputLabel(b.remap)}`;
}

export function bindTitle(b: Bind, pressMs: number): string {
  return b.note?.trim() || bindSummary(b, pressMs);
}

/** Ligado, mas acima do que as regras do jogo permitem: o motor ignora. */
export function isBlocked(b: Bind, p: Profile): boolean {
  return b.enabled && RISK_ORDER[bindRisk(b)] > RISK_ORDER[p.max_risk];
}

export const RULES_TEXT = {
  green: "Só trocas simples",
  yellow: "Trocas e sequências",
} as const;
