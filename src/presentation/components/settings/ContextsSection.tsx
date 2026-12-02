import { useCallback, useEffect, useState } from "react";
import { useAppContext } from "../../context/AppContext";
import { formatBytes, totalBytes } from "../../../domain/contexts/gc";
import { errorText } from "../../../domain/shared";
import type {
  ContextGcCandidate,
  ContextGcOutcome,
  ContextRuntimeInfo,
  ContextRuntimeState,
} from "../../../types";

const RUNTIME_LABEL: Record<ContextRuntimeState, string> = {
  active: "activo",
  starting: "arrancando",
  suspended: "suspendido",
};

function formatMilliseconds(value: number | null | undefined) {
  return value === null || value === undefined ? "sin medir" : `${value} ms`;
}

/**
 * Vista previa y borrado manual de contextos de opencode sin uso. No borra
 * nada hasta que el usuario confirma; el comando Rust revalida referencias y
 * servidores antes de tocar disco.
 */
export function ContextsSection() {
  const composition = useAppContext();
  const [runtime, setRuntime] = useState<ContextRuntimeInfo[]>([]);
  const [candidates, setCandidates] = useState<ContextGcCandidate[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<ContextGcOutcome | null>(null);

  const load = useCallback(async () => {
    try {
      const [list, states] = await Promise.all([
        composition.contexts.candidates(),
        composition.contexts.runtime(),
      ]);
      setCandidates(list);
      setRuntime(states);
      setSelected(new Set(list.map((candidate) => candidate.hash)));
      setError(null);
    } catch (err) {
      setCandidates([]);
      setError(errorText(err));
    }
  }, [composition]);

  useEffect(() => {
    // `load` consulta el disco (sistema externo) y refleja el resultado; el
    // setState ocurre después del primer await a propósito.
    // oxlint-disable-next-line react/set-state-in-effect -- vista previa externa de contextos
    void load();
  }, [load]);

  const chosen = (candidates ?? []).filter((candidate) => selected.has(candidate.hash));
  const chosenBytes = totalBytes(chosen);

  function toggle(hash: string) {
    setSelected((previous) => {
      const next = new Set(previous);
      if (next.has(hash)) next.delete(hash);
      else next.add(hash);
      return next;
    });
  }

  async function remove() {
    try {
      setBusy(true);
      setError(null);
      setOutcome(null);
      const result = await composition.provideCleanupContexts().execute(chosen);
      if (!result) return;
      setOutcome(result);
      await load();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="settings-pane">
      <div className="settings-section-head">
        <div className="section-head">
          <h3>Contextos</h3>
          <span className="muted">{candidates ? `${candidates.length} sin uso` : "cargando…"}</span>
        </div>
        <p className="muted small-text">
          Cada contexto guarda configuración, sesiones y logs de una huella de opencode. Aquí solo
          aparecen los que ya no usa ningún workspace ni feature y no tienen servidor vivo. El
          borrado es manual y definitivo.
        </p>
      </div>

      <div className="settings-section-head">
        <div className="section-head">
          <h3>Contextos abiertos</h3>
          <span className="muted">{runtime.length} huella(s)</span>
        </div>
        <p className="muted small-text">
          Un contexto suspendido conserva sus dueños, configuración y sesiones; solo se paró su
          proceso. No aparece abajo como candidato de borrado.
        </p>
      </div>

      {runtime.length > 0 ? (
        <div className="settings-list-scroll">
          {runtime.map((item) => (
            <div key={item.contextHash} className="check on">
              <span className="check-main">
                <span className="check-title">
                  <code>{item.contextHash.slice(0, 16)}</code> · {RUNTIME_LABEL[item.state]}
                </span>
                <span className="check-sub">
                  {item.workspaces.length > 0
                    ? `workspaces: ${item.workspaces.join(", ")}`
                    : "sin workspaces"}
                  {item.features.length > 0 ? ` · features: ${item.features.join(", ")}` : ""}
                  {item.state === "suspended" && item.suspendedAt
                    ? ` · suspendido ${new Date(item.suspendedAt).toLocaleString()}`
                    : ""}
                  {item.lastFreedBytes ? ` · liberó ${formatBytes(item.lastFreedBytes)}` : ""}
                  {item.lastResumeMs !== null && item.lastResumeMs !== undefined
                    ? ` · reanudación ${formatMilliseconds(item.lastResumeMs)}`
                    : ""}
                </span>
              </span>
            </div>
          ))}
        </div>
      ) : (
        <p className="muted small-text">No hay contextos arrancados ni suspendidos.</p>
      )}

      {candidates && candidates.length > 0 && (
        <div className="settings-list-scroll">
          {candidates.map((candidate) => (
            <label
              key={candidate.hash}
              className={`check ${selected.has(candidate.hash) ? "on" : ""}`}
            >
              <input
                type="checkbox"
                checked={selected.has(candidate.hash)}
                aria-label={`Borrar el contexto ${candidate.hash}`}
                onChange={() => toggle(candidate.hash)}
              />
              <span className="check-main">
                <span className="check-title">
                  <code>{candidate.hash.slice(0, 16)}</code> ·{" "}
                  {candidate.root ?? "raíz desconocida"}
                </span>
                <span className="check-sub">
                  {formatBytes(candidate.sizeBytes)} · actualizado{" "}
                  {new Date(candidate.updatedAt).toLocaleString()}
                  {candidate.staleWorkspaces.length > 0
                    ? ` · workspaces inexistentes: ${candidate.staleWorkspaces.join(", ")}`
                    : ""}
                </span>
              </span>
            </label>
          ))}
        </div>
      )}

      {candidates?.length === 0 && !error && (
        <p className="muted small-text">No hay contextos huérfanos.</p>
      )}

      {candidates && candidates.length > 0 && (
        <div className="row">
          <span className="muted small-text">
            {chosen.length} de {candidates.length} · se liberarán {formatBytes(chosenBytes)}
          </span>
          <div className="row">
            <button className="ghost" onClick={() => void load()} disabled={busy}>
              Recargar
            </button>
            <button
              className="primary"
              onClick={() => void remove()}
              disabled={busy || chosen.length === 0}
            >
              {busy ? "Borrando…" : `Liberar ${formatBytes(chosenBytes)}`}
            </button>
          </div>
        </div>
      )}

      {error && <div className="inline-error">{error}</div>}

      {outcome && (
        <div className={outcome.errors.length > 0 ? "warning-box" : "ok-box"}>
          <p>
            Se liberaron {formatBytes(outcome.freedBytes)} en {outcome.deleted.length} contexto(s).
          </p>
          {outcome.skipped.map((skip) => (
            <p key={`skip-${skip.hash}`}>
              {skip.hash.slice(0, 16)}: {skip.reason}
            </p>
          ))}
          {outcome.errors.map((failure) => (
            <p key={`error-${failure.hash}`}>
              {failure.hash.slice(0, 16)}: {failure.message}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}
