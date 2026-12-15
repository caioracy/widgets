import { bindRisk, RISK_ORDER, type Bind, type BindStatus, type Risk } from "../types";
import { InputButton, RiskBadge, Segmented, Switch } from "./common";
import { SequenceEditor } from "./SequenceEditor";

interface Props {
  bind: Bind;
  index: number;
  status?: BindStatus;
  maxRisk: Risk;
  pressMs: number;
  onChange: (b: Bind) => void;
  onDelete: () => void;
  onPick: (() => Promise<{ x: number; y: number } | null>) | null;
}

export function BindCard({ bind, index, status, maxRisk, pressMs, onChange, onDelete, onPick }: Props) {
  const risk = bindRisk(bind);
  const blocked = bind.enabled && RISK_ORDER[risk] > RISK_ORDER[maxRisk];
  const mode = bind.sequence ? "sequence" : "remap";

  const setMode = (m: "remap" | "sequence") => {
    if (m === mode) return;
    if (m === "sequence") {
      onChange({ ...bind, remap: null, sequence: [{ tap: bind.remap || "space" }] });
    } else {
      const first = bind.sequence?.find((s) => "tap" in s) as { tap: string } | undefined;
      onChange({ ...bind, sequence: null, remap: first?.tap ?? "space" });
    }
  };

  return (
    <article className={`bind-card ${bind.enabled ? "" : "disabled"} ${blocked ? "blocked" : ""}`}>
      <header className="bind-header">
        <Switch
          checked={bind.enabled}
          label={bind.enabled ? "Atalho ligado" : "Atalho desligado"}
          onChange={(v) => onChange({ ...bind, enabled: v })}
        />
        <input
          className="bind-note"
          placeholder={`Atalho #${index + 1} · descreva o que ele faz`}
          value={bind.note ?? ""}
          onChange={(e) => onChange({ ...bind, note: e.target.value || null })}
        />
        <RiskBadge risk={risk} />
        <button type="button" className="icon-btn danger" title="Excluir atalho" onClick={onDelete}>
          🗑
        </button>
      </header>

      <div className="bind-row">
        <span className="bind-label">Quando apertar</span>
        <InputButton value={bind.trigger} onChange={(v) => onChange({ ...bind, trigger: v })} />
        <Segmented
          value={mode}
          onChange={setMode}
          options={[
            { value: "remap", label: "Troca 1:1", title: "Uma tecla vira outra (verde)" },
            { value: "sequence", label: "Sequência", title: "Várias ações em ordem (amarelo)" },
          ]}
        />
        {mode === "remap" && (
          <>
            <span className="bind-label">vira</span>
            <InputButton value={bind.remap ?? "space"} onChange={(v) => onChange({ ...bind, remap: v })} />
          </>
        )}
      </div>

      {mode === "sequence" && (
        <SequenceEditor
          steps={bind.sequence ?? []}
          pressMs={pressMs}
          onPick={onPick}
          onChange={(steps) => onChange({ ...bind, sequence: steps })}
        />
      )}

      {blocked && (
        <p className="bind-warning">
          Bloqueado neste jogo: sequências são <strong>amarelas</strong> e este perfil permite só{" "}
          <strong>troca 1:1</strong>. O motor ignora este atalho. Só libere sequências se as regras do jogo permitirem.
        </p>
      )}
      {!blocked && status?.state === "active" && bind.enabled && <p className="bind-ok">Ativo no motor</p>}
    </article>
  );
}
