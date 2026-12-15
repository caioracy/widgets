import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, errorText } from "./api";
import type { EngineStatus, Profile, ProfileEntry } from "./types";
import { Sidebar } from "./components/Sidebar";
import { GamePage } from "./components/GamePage";
import { AddGameDialog } from "./components/AddGameDialog";
import { GameSettingsDialog } from "./components/GameSettingsDialog";
import { ShortcutDialog } from "./components/ShortcutDialog";
import { Dialog, PlusIcon } from "./components/ui";

type Toast = { kind: "ok" | "error"; text: string };
type Confirm = { title: string; text: string; confirm: string; action: () => Promise<void> };
type DialogState =
  | { kind: "addGame" }
  | { kind: "settings" }
  | { kind: "shortcut"; index: number | null }
  | { kind: "confirm"; confirm: Confirm }
  | null;

export default function App() {
  const [entries, setEntries] = useState<ProfileEntry[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [status, setStatus] = useState<EngineStatus | null | undefined>(undefined);
  const [dialog, setDialog] = useState<DialogState>(null);
  const [picking, setPicking] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);

  const dialogRef = useRef(dialog);
  dialogRef.current = dialog;

  const notify = useCallback((kind: Toast["kind"], text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => setToast((t) => (t?.text === text ? null : t)), 3500);
  }, []);

  /** Recarrega a lista do disco. `select` escolhe um arquivo; sem ele, mantém o atual. */
  const refresh = useCallback(async (select?: string | null) => {
    try {
      const list = await api.list();
      setEntries(list.entries);
      setListError(null);
      setSelected((cur) => {
        const want = select === undefined ? cur : select;
        return list.entries.some((e) => e.file === want) ? want : (list.entries[0]?.file ?? null);
      });
    } catch (e) {
      setListError(errorText(e));
      setEntries((cur) => cur ?? []);
    }
  }, []);

  // Carga inicial, status do motor a cada 1,5 s e recarga ao voltar para a janela.
  useEffect(() => {
    refresh();
    const poll = () => api.status().then(setStatus).catch(() => setStatus(null));
    poll();
    const id = window.setInterval(poll, 1500);
    const onFocus = () => dialogRef.current === null && refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(id);
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh]);

  const entry = useMemo(() => entries?.find((e) => e.file === selected) ?? null, [entries, selected]);
  const profile = entry?.profile ?? null;

  /** Valida com o mesmo código do motor e grava. Devolve a mensagem de erro ou `null`. */
  const persist = useCallback(
    async (p: Profile, file: string | null): Promise<string | null> => {
      try {
        const v = await api.validate(p);
        if (!v.ok) return v.error ?? "Configuração inválida.";
        const saved = await api.save(file, p);
        await refresh(saved);
        return null;
      } catch (e) {
        return errorText(e);
      }
    },
    [refresh],
  );

  const saveProfile = useCallback(
    async (p: Profile, okText?: string) => {
      const err = await persist(p, selected);
      if (err) notify("error", err);
      else if (okText) notify("ok", okText);
      return err;
    },
    [persist, selected, notify],
  );

  const pick = useCallback(async () => {
    setPicking(true);
    try {
      const r = await api.pick();
      return r ? { x: r.x, y: r.y } : null;
    } catch (e) {
      notify("error", errorText(e));
      return null;
    } finally {
      setPicking(false);
      const win = getCurrentWindow();
      await win.unminimize().catch(() => {});
      await win.setFocus().catch(() => {});
    }
  }, [notify]);

  // Esc na janela do editor cancela a captura sem fechar o diálogo de baixo.
  useEffect(() => {
    if (!picking) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopImmediatePropagation();
      api.cancelPick().catch(() => {});
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [picking]);

  const close = useCallback(() => setDialog(null), []);

  const confirmDeleteGame = () => {
    if (!entry) return;
    const name = entry.profile?.name ?? entry.file;
    setDialog({
      kind: "confirm",
      confirm: {
        title: `Excluir ${name}?`,
        text: "Todos os atalhos deste jogo serão apagados. Isso não pode ser desfeito.",
        confirm: "Excluir jogo",
        action: async () => {
          try {
            await api.remove(entry.file);
            await refresh(null);
            notify("ok", `${name} foi excluído.`);
          } catch (e) {
            notify("error", errorText(e));
          }
        },
      },
    });
  };

  const confirmDeleteShortcut = (index: number) => {
    if (!profile) return;
    setDialog({
      kind: "confirm",
      confirm: {
        title: "Excluir este atalho?",
        text: "Ele deixa de funcionar imediatamente.",
        confirm: "Excluir atalho",
        action: async () => {
          await saveProfile({ ...profile, bind: profile.bind.filter((_, i) => i !== index) }, "Atalho excluído.");
        },
      },
    });
  };

  const allProcesses = useMemo(
    () => (entries ?? []).flatMap((e) => e.profile?.processes ?? []).map((p) => p.toLowerCase()),
    [entries],
  );

  return (
    <div className="app">
      <Sidebar
        entries={entries ?? []}
        selected={selected}
        status={status}
        onSelect={setSelected}
        onAddGame={() => setDialog({ kind: "addGame" })}
        onToggle={() => api.toggle().then(setStatus).catch((e) => notify("error", errorText(e)))}
        onStartEngine={() =>
          api
            .startEngine()
            .then(() => window.setTimeout(() => api.status().then(setStatus).catch(() => {}), 600))
            .catch((e) => notify("error", errorText(e)))
        }
      />

      <main className="main">
        {listError && <div className="notice warn page-notice">Não foi possível ler a pasta de perfis: {listError}</div>}

        {entries === null ? null : entries.length === 0 ? (
          <Welcome onAdd={() => setDialog({ kind: "addGame" })} />
        ) : profile ? (
          <GamePage
            profile={profile}
            status={status}
            onOpenShortcut={(index) => setDialog({ kind: "shortcut", index })}
            onToggleShortcut={(i, enabled) =>
              saveProfile({ ...profile, bind: profile.bind.map((b, j) => (j === i ? { ...b, enabled } : b)) })
            }
            onOpenSettings={() => setDialog({ kind: "settings" })}
            onDelete={confirmDeleteGame}
            onOpenFolder={() => api.openDir().catch((e) => notify("error", errorText(e)))}
          />
        ) : entry ? (
          <div className="page">
            <header className="page-header">
              <div className="page-heading">
                <h1>{entry.file}</h1>
                <p className="page-meta">Este arquivo não pôde ser lido</p>
              </div>
            </header>
            <div className="notice warn">{entry.error}</div>
            <p className="muted">
              Corrija o arquivo num editor de texto e volte para esta janela; a lista se atualiza sozinha.
            </p>
            <div className="row-actions">
              <button
                type="button"
                className="button"
                onClick={() => api.openDir().catch((e) => notify("error", errorText(e)))}
              >
                Abrir pasta de perfis
              </button>
              <button type="button" className="button ghost danger" onClick={confirmDeleteGame}>
                Excluir arquivo
              </button>
            </div>
          </div>
        ) : null}
      </main>

      {dialog?.kind === "addGame" && (
        <AddGameDialog
          existingProcesses={allProcesses}
          onCreate={async (p) => {
            const err = await persist(p, null);
            if (!err) {
              close();
              notify("ok", `${p.name} adicionado.`);
            }
            return err;
          }}
          onClose={close}
        />
      )}

      {dialog?.kind === "settings" && profile && (
        <GameSettingsDialog
          profile={profile}
          onSave={async (p) => {
            const err = await persist(p, selected);
            if (!err) close();
            return err;
          }}
          onDelete={confirmDeleteGame}
          onClose={close}
        />
      )}

      {dialog?.kind === "shortcut" && profile && (
        <ShortcutDialog
          profile={profile}
          index={dialog.index}
          onPick={status ? pick : null}
          onSave={async (bind) => {
            const binds =
              dialog.index === null
                ? [...profile.bind, bind]
                : profile.bind.map((b, i) => (i === dialog.index ? bind : b));
            const err = await persist({ ...profile, bind: binds }, selected);
            if (!err) close();
            return err;
          }}
          onDelete={() => dialog.index !== null && confirmDeleteShortcut(dialog.index)}
          onClose={close}
        />
      )}

      {dialog?.kind === "confirm" && <ConfirmDialog confirm={dialog.confirm} onClose={close} />}

      {picking && (
        <div className="backdrop top">
          <div className="dialog sm" role="dialog" aria-modal="true" aria-label="Marcar posição">
            <header className="dialog-header">
              <h2>Marque a posição no jogo</h2>
            </header>
            <div className="dialog-body">
              <ol className="pick-steps">
                <li>Vá para o jogo (Alt+Tab).</li>
                <li>Pare o cursor sobre o ponto desejado, sem clicar.</li>
                <li>
                  Aperte <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>F11</kbd>.
                </li>
              </ol>
              <p className="muted small">O jogo não recebe nada enquanto isso. Esc cancela.</p>
            </div>
            <footer className="dialog-footer">
              <button type="button" className="button" onClick={() => api.cancelPick().catch(() => {})}>
                Cancelar
              </button>
            </footer>
          </div>
        </div>
      )}

      {toast && (
        <div className={`toast ${toast.kind}`} role="status">
          {toast.text}
        </div>
      )}
    </div>
  );
}

function Welcome({ onAdd }: { onAdd: () => void }) {
  return (
    <div className="welcome">
      <h1>Atalhos para os seus jogos</h1>
      <p>
        Escolha um jogo e diga o que cada botão deve fazer. Os atalhos só funcionam com o jogo em primeiro plano e
        respeitam as regras que você definir para ele.
      </p>
      <button type="button" className="button primary large" onClick={onAdd}>
        <PlusIcon /> Adicionar meu primeiro jogo
      </button>
    </div>
  );
}

function ConfirmDialog({ confirm, onClose }: { confirm: Confirm; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  return (
    <Dialog
      size="sm"
      title={confirm.title}
      description={confirm.text}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="button ghost" onClick={onClose}>
            Cancelar
          </button>
          <button
            type="button"
            className="button danger"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              await confirm.action();
              onClose();
            }}
          >
            {confirm.confirm}
          </button>
        </>
      }
    />
  );
}
