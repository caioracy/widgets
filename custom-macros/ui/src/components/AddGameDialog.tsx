import { useState } from "react";
import type { OpenWindow, Profile } from "../types";
import { Dialog } from "./ui";
import { WindowPicker } from "./WindowPicker";

/** Cria um jogo escolhendo a janela dele; digitar o .exe fica como alternativa. */
export function AddGameDialog(props: {
  existingProcesses: string[];
  onCreate: (p: Profile) => Promise<string | null>;
  onClose: () => void;
}) {
  const [picked, setPicked] = useState<OpenWindow | null>(null);
  const [manual, setManual] = useState(false);
  const [exe, setExe] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const process = manual ? normalizeExe(exe) : picked?.process ?? "";
  const gameName = name.trim() || (manual ? "" : picked?.title ?? "");
  const ready = !!process && !!gameName;

  const create = async () => {
    if (!ready) return;
    setSaving(true);
    const err = await props.onCreate({
      name: gameName,
      processes: [process],
      max_risk: "green",
      press_ms: 15,
      bind: [],
    });
    setSaving(false);
    if (err) setError(err);
  };

  return (
    <Dialog
      title="Adicionar jogo"
      description={manual ? "Informe o executável do jogo." : "Abra o jogo e escolha a janela dele."}
      onClose={props.onClose}
      footer={
        <>
          <button type="button" className="link" onClick={() => setManual((m) => !m)}>
            {manual ? "Escolher numa janela aberta" : "Digitar o executável"}
          </button>
          <span className="toolbar-spacer" />
          <button type="button" className="button ghost" onClick={props.onClose}>
            Cancelar
          </button>
          <button type="button" className="button primary" disabled={!ready || saving} onClick={create}>
            Adicionar
          </button>
        </>
      }
    >
      {manual ? (
        <div className="form-section">
          <label className="form-label" htmlFor="exe">
            Executável
          </label>
          <input id="exe" className="input" placeholder="jogo.exe" value={exe} onChange={(e) => setExe(e.target.value)} autoFocus />
          <p className="field-hint">Com o motor rodando, você vê o nome no log ("Foco: …").</p>
        </div>
      ) : (
        <WindowPicker
          selected={picked}
          exclude={props.existingProcesses}
          onSelect={(w) => {
            setPicked(w);
            setName("");
            setError(null);
          }}
        />
      )}

      {(manual || picked) && (
        <div className="form-section">
          <label className="form-label" htmlFor="game-name">
            Nome do jogo
          </label>
          <input
            id="game-name"
            className="input"
            value={name}
            placeholder={manual ? "Ex.: Wardogs" : picked?.title}
            onChange={(e) => setName(e.target.value)}
          />
        </div>
      )}

      {error && <p className="form-status error">{error}</p>}
    </Dialog>
  );
}

function normalizeExe(s: string): string {
  const n = s.trim().toLowerCase().split(/[\\/]/).pop() ?? "";
  return !n ? "" : n.endsWith(".exe") ? n : `${n}.exe`;
}
