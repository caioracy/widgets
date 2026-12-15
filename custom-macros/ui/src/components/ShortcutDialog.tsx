import { useState } from "react";
import type { Bind, Profile } from "../types";
import { bindSummary } from "../format";
import { inputLabel } from "../keys";
import { ChoiceCard, Dialog, KeyCapture } from "./ui";
import { StepList } from "./StepList";

interface Props {
  profile: Profile;
  /** Índice do atalho editado; `null` = novo. */
  index: number | null;
  onPick: (() => Promise<{ x: number; y: number } | null>) | null;
  /** Salva; devolve uma mensagem de erro ou `null`. */
  onSave: (bind: Bind) => Promise<string | null>;
  onDelete: () => void;
  onClose: () => void;
}

export function ShortcutDialog({ profile, index, onPick, onSave, onDelete, onClose }: Props) {
  const existing = index === null ? null : profile.bind[index];
  const [bind, setBind] = useState<Bind>(
    existing ? structuredClone(existing) : { trigger: "", remap: "", enabled: true },
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const isSequence = !!bind.sequence;
  const sequencesAllowed = profile.max_risk !== "green";
  const set = (patch: Partial<Bind>) => {
    setError(null);
    setBind((b) => ({ ...b, ...patch }));
  };

  const missing = !bind.trigger
    ? "Escolha a tecla ou botão do atalho."
    : !isSequence && !bind.remap
      ? "Escolha a tecla que o jogo vai receber."
      : isSequence && !bind.sequence?.length
        ? "Adicione pelo menos um passo."
        : null;

  const usesMainClick = bind.trigger === "mouse_left" || bind.trigger === "mouse_right";

  const save = async () => {
    if (missing) return;
    setSaving(true);
    const err = await onSave({ ...bind, note: bind.note?.trim() || null });
    setSaving(false);
    if (err) setError(err);
  };

  return (
    <Dialog
      size="lg"
      title={existing ? "Editar atalho" : "Novo atalho"}
      onClose={onClose}
      footer={
        <>
          {existing && (
            <button type="button" className="button ghost danger" onClick={onDelete}>
              Excluir atalho
            </button>
          )}
          <span className="toolbar-spacer" />
          <button type="button" className="button ghost" onClick={onClose}>
            Cancelar
          </button>
          <button type="button" className="button primary" disabled={!!missing || saving} onClick={save}>
            {saving ? "Salvando…" : "Salvar"}
          </button>
        </>
      }
    >
      <section className="form-section">
        <h3 className="form-label">Quando eu apertar</h3>
        <KeyCapture size="lg" value={bind.trigger} onChange={(v) => set({ trigger: v })} placeholder="Clique e aperte a tecla ou botão" />
        {usesMainClick && (
          <p className="notice warn">
            Usar o {inputLabel(bind.trigger).toLowerCase()} como atalho muda o clique normal dentro do jogo.
          </p>
        )}
      </section>

      <section className="form-section">
        <h3 className="form-label">O jogo recebe</h3>
        <div className="choices" role="radiogroup">
          <ChoiceCard
            selected={!isSequence}
            title="Outra tecla"
            description="Troca simples: o botão passa a funcionar como outra tecla."
            onSelect={() => set({ sequence: null, remap: bind.remap || firstTap(bind) || "" })}
          />
          <ChoiceCard
            selected={isSequence}
            title="Uma sequência"
            description="Vários passos em ordem, como clicar e confirmar."
            onSelect={() => set({ remap: null, sequence: bind.sequence ?? (bind.remap ? [{ tap: bind.remap }] : []) })}
          />
        </div>

        {isSequence && !sequencesAllowed && (
          <p className="notice warn">
            As regras de {profile.name} estão como "só trocas simples", então este atalho vai ficar bloqueado. Mude as
            regras nas configurações do jogo apenas se o jogo permitir macros.
          </p>
        )}

        <div className="choice-detail">
          {isSequence ? (
            <StepList
              steps={bind.sequence ?? []}
              pressMs={profile.press_ms}
              onPick={onPick}
              onChange={(steps) => set({ sequence: steps })}
            />
          ) : (
            <KeyCapture value={bind.remap ?? ""} onChange={(v) => set({ remap: v })} placeholder="Escolher tecla" />
          )}
        </div>
      </section>

      <section className="form-section">
        <label className="form-label" htmlFor="bind-name">
          Nome <span className="optional">opcional</span>
        </label>
        <input
          id="bind-name"
          className="input"
          value={bind.note ?? ""}
          placeholder={missing ? "Ex.: Selecionar time" : bindSummary(bind, profile.press_ms)}
          onChange={(e) => set({ note: e.target.value })}
        />
      </section>

      {(error || missing) && <p className={`form-status${error ? " error" : ""}`}>{error ?? missing}</p>}
    </Dialog>
  );
}

function firstTap(b: Bind): string | undefined {
  const s = b.sequence?.find((x) => "tap" in x) as { tap: string } | undefined;
  return s?.tap;
}
