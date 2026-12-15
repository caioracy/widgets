import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, errorText } from "./api";
import type { EngineStatus, PickResult, Profile, ProfileEntry, Validation } from "./types";
import { Sidebar } from "./components/Sidebar";
import { ProfileEditor } from "./components/ProfileEditor";
import { Modal } from "./components/common";

const NEW_PROFILE: Profile = { name: "Novo perfil", processes: [], max_risk: "green", press_ms: 15, bind: [] };

type Toast = { kind: "ok" | "error"; text: string };
type Confirm = { title: string; text: string; confirm: string; danger?: boolean; action: () => void };

export default function App() {
  const [entries, setEntries] = useState<ProfileEntry[]>([]);
  const [listError, setListError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [isNew, setIsNew] = useState(false);
  const [draft, setDraft] = useState<Profile | null>(null);
  const [original, setOriginal] = useState("");
  const [validation, setValidation] = useState<Validation | null>(null);
  const [status, setStatus] = useState<EngineStatus | null | undefined>(undefined);
  const [saving, setSaving] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);
  const [confirm, setConfirm] = useState<Confirm | null>(null);
  const [picking, setPicking] = useState(false);

  const dirty = draft !== null && JSON.stringify(draft) !== original;
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  const selectedRef = useRef(selected);
  selectedRef.current = selected;

  const notify = useCallback((kind: Toast["kind"], text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => setToast((t) => (t?.text === text ? null : t)), 3500);
  }, []);

  const openEntry = useCallback((e: ProfileEntry | undefined) => {
    setIsNew(false);
    setSelected(e?.file ?? null);
    setDraft(e?.profile ? structuredClone(e.profile) : null);
    setOriginal(e?.profile ? JSON.stringify(e.profile) : "");
  }, []);

  /**
   * Recarrega a lista. `select` abre um arquivo específico (`null` = o primeiro).
   * Sem `select`, o perfil aberto acompanha a versão do disco se não tiver alterações.
   */
  const refreshList = useCallback(
    async (select?: string | null) => {
      try {
        const list = await api.list();
        setEntries(list.entries);
        setListError(null);
        if (select === undefined && dirtyRef.current) return;
        const target = select === undefined ? selectedRef.current : select;
        const entry = list.entries.find((e) => e.file === target) ?? list.entries[0];
        openEntry(entry);
      } catch (e) {
        setListError(errorText(e));
      }
    },
    [openEntry],
  );

  // Carga inicial, status do motor a cada 1,5 s e recarga ao voltar para a janela.
  useEffect(() => {
    refreshList();
    const poll = () => api.status().then(setStatus).catch(() => setStatus(null));
    poll();
    const id = window.setInterval(poll, 1500);
    const onFocus = () => !dirtyRef.current && refreshList();
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(id);
      window.removeEventListener("focus", onFocus);
    };
  }, [refreshList]);

  // Valida com o mesmo código do motor a cada alteração (com um pequeno atraso).
  useEffect(() => {
    if (!draft) return setValidation(null);
    const id = window.setTimeout(() => api.validate(draft).then(setValidation).catch(() => {}), 150);
    return () => window.clearTimeout(id);
  }, [draft]);

  const guard = (action: () => void) => {
    if (!dirty) return action();
    setConfirm({
      title: "Descartar alterações?",
      text: "Este perfil tem alterações não salvas.",
      confirm: "Descartar",
      danger: true,
      action,
    });
  };

  const save = useCallback(async () => {
    if (!draft || !dirty || !validation?.ok) return;
    setSaving(true);
    try {
      const file = await api.save(isNew ? null : selected, draft);
      setIsNew(false);
      await refreshList(file);
      notify("ok", status ? "Salvo. O motor já está usando a nova versão." : "Salvo.");
    } catch (e) {
      notify("error", `Não foi possível salvar: ${errorText(e)}`);
    } finally {
      setSaving(false);
    }
  }, [draft, dirty, validation, isNew, selected, refreshList, notify, status]);

  // Ctrl+S salva.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [save]);

  const pick = useCallback(async (): Promise<PickResult | null> => {
    setPicking(true);
    try {
      const r = await api.pick();
      const win = getCurrentWindow();
      await win.unminimize().catch(() => {});
      await win.setFocus().catch(() => {});
      return r;
    } catch (e) {
      notify("error", errorText(e));
      return null;
    } finally {
      setPicking(false);
    }
  }, [notify]);

  const selectedEntry = useMemo(() => entries.find((e) => e.file === selected), [entries, selected]);

  return (
    <div className="app">
      <Sidebar
        entries={entries}
        selected={selected}
        draftIsNew={isNew}
        draftName={isNew ? draft?.name ?? "" : ""}
        dirty={dirty}
        status={status}
        onSelect={(file) => guard(() => openEntry(entries.find((e) => e.file === file)))}
        onNew={() =>
          guard(() => {
            setIsNew(true);
            setDraft(structuredClone(NEW_PROFILE));
            setOriginal("");
          })
        }
        onToggle={() => api.toggle().then(setStatus).catch((e) => notify("error", errorText(e)))}
        onStartEngine={() =>
          api
            .startEngine()
            .then(() => notify("ok", "Motor iniciado."))
            .catch((e) => notify("error", errorText(e)))
        }
        onOpenDir={() => api.openDir().catch((e) => notify("error", errorText(e)))}
      />

      <main className="main">
        {listError && <div className="banner error">⚠ {listError}</div>}
        {draft ? (
          <ProfileEditor
            profile={draft}
            isNew={isNew}
            validation={validation}
            dirty={dirty}
            saving={saving}
            status={status}
            onChange={setDraft}
            onSave={save}
            onPick={pick}
            onDiscard={() => openEntry(selectedEntry)}
            onDelete={() =>
              setConfirm({
                title: `Excluir "${draft.name}"?`,
                text: `O arquivo ${selected} será apagado da pasta de perfis.`,
                confirm: "Excluir",
                danger: true,
                action: async () => {
                  try {
                    await api.remove(selected!);
                    await refreshList(null);
                    notify("ok", "Perfil excluído.");
                  } catch (e) {
                    notify("error", errorText(e));
                  }
                },
              })
            }
          />
        ) : selectedEntry?.error ? (
          <div className="empty">
            <h2>{selectedEntry.file}</h2>
            <div className="banner error">⚠ Este arquivo não pôde ser lido: {selectedEntry.error}</div>
            <p className="muted">Corrija o arquivo num editor de texto; a lista atualiza quando você voltar.</p>
          </div>
        ) : (
          <div className="empty">
            <h2>Nenhum perfil</h2>
            <p className="muted">Crie um perfil para o seu jogo com "+ Novo".</p>
          </div>
        )}
      </main>

      {picking && (
        <Modal
          title="Aponte na janela do jogo"
          footer={
            <button type="button" className="btn" onClick={() => api.cancelPick().catch(() => {})}>
              Cancelar
            </button>
          }
        >
          <ol className="pick-steps">
            <li>Vá para o jogo (Alt+Tab).</li>
            <li>Coloque o cursor sobre o ponto desejado, sem clicar.</li>
            <li>
              Aperte <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>F11</kbd>. <kbd>Esc</kbd> cancela.
            </li>
          </ol>
          <p className="muted">O jogo não recebe nenhuma tecla nem clique durante a captura.</p>
        </Modal>
      )}

      {confirm && (
        <Modal
          title={confirm.title}
          onClose={() => setConfirm(null)}
          footer={
            <>
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Cancelar
              </button>
              <button
                type="button"
                className={`btn ${confirm.danger ? "danger-solid" : "primary"}`}
                onClick={() => {
                  setConfirm(null);
                  confirm.action();
                }}
              >
                {confirm.confirm}
              </button>
            </>
          }
        >
          <p>{confirm.text}</p>
        </Modal>
      )}

      {toast && <div className={`toast ${toast.kind}`}>{toast.text}</div>}
    </div>
  );
}
