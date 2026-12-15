import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import type { OpenWindow } from "../types";

/** Lista as janelas abertas para o usuário escolher o jogo (em vez de digitar o .exe). */
export function WindowPicker(props: {
  selected: OpenWindow | null;
  onSelect: (w: OpenWindow) => void;
  exclude?: string[];
}) {
  const [windows, setWindows] = useState<OpenWindow[] | null>(null);
  const [query, setQuery] = useState("");

  const load = useCallback(() => {
    setWindows(null);
    api.windows().then(setWindows).catch(() => setWindows([]));
  }, []);
  useEffect(load, [load]);

  const q = query.trim().toLowerCase();
  const excluded = new Set((props.exclude ?? []).map((p) => p.toLowerCase()));
  const visible = (windows ?? []).filter(
    (w) =>
      !excluded.has(w.process.toLowerCase()) &&
      (!q || w.title.toLowerCase().includes(q) || w.process.toLowerCase().includes(q)),
  );

  return (
    <div className="window-picker">
      <div className="picker-search">
        <input
          className="input"
          placeholder="Buscar janela"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          autoFocus
        />
        <button type="button" className="button ghost small" onClick={load}>
          Atualizar
        </button>
      </div>
      <ul className="picker-list" role="listbox" aria-label="Janelas abertas">
        {windows === null && <li className="picker-empty">Procurando janelas…</li>}
        {windows !== null && visible.length === 0 && (
          <li className="picker-empty">
            {q ? "Nenhuma janela com esse nome." : "Nenhuma janela encontrada. Abra o jogo e clique em Atualizar."}
          </li>
        )}
        {visible.map((w) => {
          const selected = props.selected?.process === w.process;
          return (
            <li key={w.process}>
              <button
                type="button"
                role="option"
                aria-selected={selected}
                className={`picker-item${selected ? " selected" : ""}`}
                onClick={() => props.onSelect(w)}
              >
                <span className="picker-title">{w.title}</span>
                <span className="picker-process">{w.process}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
