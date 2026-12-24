/** Pestaña Contexto del Inspector: ventana, caché, buckets y prompt crudo. */
import { useState } from "react";
import { formatBytes, formatPercent } from "../../../domain/shared";
import { formatCount, formatTokens } from "../../../domain/chat/usage";
import {
  clipContextText,
  contextBucketLabel,
  contextCacheRatio,
  contextNearCompaction,
  contextRawRoleLabel,
  contextRawSlotLabel,
  contextTriggerRatio,
  contextWindowRatio,
  groupContextRawParts,
  type SessionContextRaw,
  type SessionContextUsage,
} from "../../../domain/chat/context";
import { Line } from "./shared";

function ContextBar({
  ratio,
  triggerRatio,
}: {
  ratio: number | null;
  triggerRatio: number | null;
}) {
  const value = ratio === null ? 0 : Math.max(0, Math.min(1, ratio));
  const trigger = triggerRatio === null ? null : Math.max(0, Math.min(1, triggerRatio));
  return (
    <>
      <meter
        className="sr-only"
        min={0}
        max={100}
        value={Math.round(value * 100)}
        aria-label="Ventana de contexto"
      />
      <div className="inspector-bar context-bar" aria-hidden="true">
        <span style={{ width: `${value * 100}%` }} />
        {trigger !== null && (
          <i
            className="context-trigger"
            style={{ left: `${trigger * 100}%` }}
            title="Trigger de compactación"
          />
        )}
      </div>
    </>
  );
}

type Props = {
  sessionId: string | null;
  usage: SessionContextUsage | null;
  error: string | null;
  raw: SessionContextRaw | null;
  rawLoading: boolean;
  rawError: string | null;
  onLoadRaw: () => Promise<void>;
};

export function ContextTab({
  sessionId,
  usage,
  error,
  raw,
  rawLoading,
  rawError,
  onLoadRaw,
}: Props) {
  const [showRaw, setShowRaw] = useState(false);

  if (!sessionId) {
    return (
      <div className="inspector-body">
        <section className="inspector-section">
          <h3>Contexto</h3>
          <p className="inspector-empty">Abre una sesión para ver su ventana de contexto.</p>
        </section>
      </div>
    );
  }

  const contextWindow = usage?.window;
  const ratio = contextWindow ? contextWindowRatio(contextWindow) : null;
  const triggerRatio = contextWindow ? contextTriggerRatio(contextWindow) : null;
  const nearTrigger = contextWindow ? contextNearCompaction(contextWindow) : false;
  const trigger = contextWindow?.compactionTrigger;
  const reachedTrigger = Boolean(
    trigger && trigger > 0 && (contextWindow?.measured ?? 0) >= trigger,
  );
  const lastCacheRatio = usage ? contextCacheRatio(usage.cache.last) : null;

  function toggleRaw() {
    if (showRaw) {
      setShowRaw(false);
      return;
    }
    setShowRaw(true);
    if (!raw && !rawLoading) void onLoadRaw();
  }

  return (
    <div className="inspector-body">
      {error && <div className="inline-error small-text">{error}</div>}

      {usage && contextWindow ? (
        <>
          <section className="inspector-section">
            <h3>Ventana de contexto</h3>
            <Line
              label="Medido / límite"
              value={`${formatTokens(contextWindow.measured)} / ${formatTokens(
                contextWindow.limit,
              )}`}
            />
            <Line label="Uso" value={ratio === null ? "—" : formatPercent(ratio * 100)} />
            <ContextBar ratio={ratio} triggerRatio={triggerRatio} />
            {trigger !== undefined && trigger > 0 && (
              <Line label="Trigger de compactación" value={formatTokens(trigger)} />
            )}
            {contextWindow.reserve !== undefined && contextWindow.reserve > 0 && (
              <Line label="Reserva" value={formatTokens(contextWindow.reserve)} />
            )}
            {reachedTrigger ? (
              <output className="context-warning">Se alcanzó el trigger de compactación.</output>
            ) : nearTrigger ? (
              <output className="context-warning">Cerca del trigger de compactación.</output>
            ) : null}
            {ratio !== null && ratio >= 1 && (
              <output className="context-warning">Límite de contexto alcanzado.</output>
            )}
            <Line
              label="Compactaciones"
              value={`${formatCount(usage.compactionCount)}${
                usage.compacted ? " · sesión compactada" : ""
              }`}
            />
            <Line label="Pasos" value={formatCount(usage.steps.length)} />
            {usage.media.count > 0 && (
              <Line
                label="Media"
                value={`${formatCount(usage.media.count)} · ${formatBytes(usage.media.bytes)}`}
              />
            )}
            {contextWindow.model && (
              <p
                className="inspector-note"
                title={`${contextWindow.model.providerID}/${contextWindow.model.id}`}
              >
                {contextWindow.model.providerID}/{contextWindow.model.id}
              </p>
            )}
          </section>

          <section className="inspector-section">
            <h3>Caché</h3>
            <Line
              label="Acierto (última)"
              value={lastCacheRatio === null ? "—" : formatPercent(lastCacheRatio * 100)}
            />
            <Line
              label="Última"
              value={`${formatTokens(usage.cache.last.cacheRead)} lectura · ${formatTokens(
                usage.cache.last.input,
              )} entrada · ${formatTokens(usage.cache.last.cacheWrite)} escritura`}
            />
            <Line
              label="Sesión"
              value={`${formatTokens(usage.cache.session.cacheRead)} lectura · ${formatTokens(
                usage.cache.session.input,
              )} entrada · ${formatTokens(usage.cache.session.cacheWrite)} escritura`}
            />
            <Line label="Fallos de caché" value={formatCount(usage.cache.misses)} />
          </section>

          <section className="inspector-section">
            <h3>
              Desglose por bucket
              <span className="inspector-count">{usage.buckets.length}</span>
            </h3>
            {usage.buckets.length === 0 ? (
              <p className="inspector-empty">Sin buckets de contexto.</p>
            ) : (
              usage.buckets.map((bucket) => (
                <div className="context-bucket" key={bucket.id}>
                  <div className="inspector-line">
                    <span>{contextBucketLabel(bucket.id)}</span>
                    <span className="inspector-value">{formatTokens(bucket.tokens)}</span>
                  </div>
                  <span className="inspector-muted">
                    {formatCount(bucket.count)} {bucket.count === 1 ? "elemento" : "elementos"}
                  </span>
                  {bucket.items.length > 0 && (
                    <details className="context-bucket-items">
                      <summary>{bucket.items.length} principales</summary>
                      {bucket.items.map((item) => (
                        <div className="inspector-line context-bucket-item" key={item.id}>
                          <span title={item.label}>{item.label}</span>
                          <span className="inspector-value">{formatTokens(item.tokens)}</span>
                        </div>
                      ))}
                    </details>
                  )}
                </div>
              ))
            )}
          </section>
        </>
      ) : (
        <section className="inspector-section">
          <h3>Ventana de contexto</h3>
          <p className="inspector-empty">
            Sin desglose de contexto. El servidor puede no exponer `contextUsage` (requiere opencode
            2.6+).
          </p>
        </section>
      )}

      <section className="inspector-section">
        <h3>Prompt crudo</h3>
        <button type="button" className="ghost" aria-expanded={showRaw} onClick={toggleRaw}>
          {showRaw ? "Ocultar prompt crudo" : "Mostrar prompt crudo"}
        </button>
        {showRaw && (
          <div className="context-raw">
            {rawLoading && <p className="inspector-empty">Cargando prompt crudo…</p>}
            {rawError && <div className="inline-error small-text">{rawError}</div>}
            {!rawLoading && !rawError && !raw && (
              <p className="inspector-empty">Sin prompt crudo disponible.</p>
            )}
            {raw && (
              <>
                <Line label="Medido" value={formatTokens(raw.measuredPrompt)} />
                <Line
                  label="Fuente"
                  value={raw.source === "estimated" ? "estimado" : "lectura real"}
                />
                {raw.parts.length === 0 ? (
                  <p className="inspector-empty">Sin partes en el prompt.</p>
                ) : (
                  groupContextRawParts(raw.parts).map((group) => (
                    <div className="context-raw-group" key={`${group.slot}:${group.role}`}>
                      <div className="inspector-subhead">
                        <span>
                          {contextRawSlotLabel(group.slot)} · {contextRawRoleLabel(group.role)}
                        </span>
                        <span className="inspector-muted">{formatTokens(group.tokens)}</span>
                      </div>
                      {group.parts.map((part) => {
                        const clipped = part.text !== undefined ? clipContextText(part.text) : null;
                        return (
                          <details className="context-raw-part" key={`${part.index}:${part.wire}`}>
                            <summary>
                              <span>{part.title || `Parte ${part.index + 1}`}</span>
                              <span className="inspector-muted">
                                {formatTokens(part.tokens)} · {formatCount(part.chars)} car.
                              </span>
                            </summary>
                            {part.meta && <p className="inspector-note">{part.meta}</p>}
                            {clipped ? (
                              <pre className="context-raw-text">
                                {clipped.text}
                                {clipped.truncated
                                  ? `\n… (recortado: ${formatCount(
                                      clipped.totalChars,
                                    )} caracteres en total)`
                                  : ""}
                              </pre>
                            ) : (
                              <p className="inspector-empty">Sin texto incluido.</p>
                            )}
                          </details>
                        );
                      })}
                    </div>
                  ))
                )}
              </>
            )}
          </div>
        )}
      </section>
    </div>
  );
}
