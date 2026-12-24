import { useEffect, useMemo, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { useBudgetAlerts } from "../hooks/useBudgetAlerts";
import { useInspectorData } from "../hooks/useInspectorData";
import { errorText, formatBytes, formatPercent } from "../../domain/shared";
import { mcpAction, mcpStateLabel, readableMcpError } from "../../domain/chat/mcp";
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
} from "../../domain/chat/context";
import {
  activityBars,
  budgetLevel,
  budgetRatio,
  cacheRatio as computeCacheRatio,
  contextRatio as computeContextRatio,
  formatActivityDay,
  formatCost,
  formatCount,
  formatTokens,
  sortModelUsage,
  totalTokens,
  usageModelKey,
  type UsageRange,
} from "../../domain/chat/usage";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { AgentFilter, ServerInfo, SkillRef, Workspace } from "../../types";
import { ChangesPanel } from "./ChangesPanel";
import { FilesPanel } from "./FilesPanel";
import { MediaPanel } from "./MediaPanel";
import { SessionLogsPanel } from "./SessionLogsPanel";

export type InspectorTab = "resumen" | "contexto" | "cambios" | "ficheros" | "logs" | "media";

type Props = {
  workspace: Workspace;
  client: ChatServer;
  server: ServerInfo;
  sessionId: string | null;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  tab?: InspectorTab;
};

function resetText(at: number) {
  const delta = at - Date.now();
  if (!Number.isFinite(at) || delta <= 0) return "ahora";
  const minutes = Math.round(delta / 60_000);
  if (minutes < 60) return `en ${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `en ${hours} h ${minutes % 60} min`;
  return `en ${Math.round(hours / 24)} d`;
}

/* El estado de cada MCP se normaliza en domain/chat/mcp. */
function Bar({ ratio }: { ratio: number | null }) {
  const value = ratio === null ? 0 : Math.max(0, Math.min(1, ratio));
  return (
    <div className="inspector-bar">
      <span style={{ width: `${value * 100}%` }} />
    </div>
  );
}

function Line({ label, value }: { label: string; value: string }) {
  return (
    <div className="inspector-line">
      <span>{label}</span>
      <span className="inspector-value">{value}</span>
    </div>
  );
}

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

type ContextPanelProps = {
  sessionId: string | null;
  usage: SessionContextUsage | null;
  error: string | null;
  raw: SessionContextRaw | null;
  rawLoading: boolean;
  rawError: string | null;
  onLoadRaw: () => Promise<void>;
};

function ContextPanel({
  sessionId,
  usage,
  error,
  raw,
  rawLoading,
  rawError,
  onLoadRaw,
}: ContextPanelProps) {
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

export function Inspector({
  workspace,
  client,
  server,
  sessionId,
  onUpdated,
  tab = "resumen",
}: Props) {
  const root = useAppContext();
  const [savingMcp, setSavingMcp] = useState<string | null>(null);
  const [savingSkill, setSavingSkill] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [usageRange, setUsageRange] = useState<UsageRange>("30d");

  const {
    project,
    session,
    identity,
    usage,
    models,
    statuses,
    resources,
    stats,
    statsError,
    contextUsage,
    contextError,
    contextRaw,
    contextRawLoading,
    contextRawError,
    monthlyBudget,
    location,
    timeZone,
    refresh,
    refreshMcp,
    loadContextRaw,
  } = useInspectorData({
    client,
    root,
    workspace,
    server,
    sessionId,
    usageRange,
    active: tab === "resumen" || tab === "contexto",
    contextActive: tab === "contexto",
  });

  const [agentFilter, setAgentFilter] = useState<AgentFilter | null>(null);
  const activeAgent = identity?.agent ?? null;
  const activeProfileId = identity?.profileId ?? workspace.profileId ?? null;

  useEffect(() => {
    let alive = true;
    if (!activeAgent || !activeProfileId) {
      // oxlint-disable-next-line react/set-state-in-effect -- sin agente no hay recorte que mostrar
      setAgentFilter(null);
      return;
    }
    void root.profiles
      .list()
      .then((items) => {
        const profile = items.find((item) => item.id === activeProfileId);
        if (alive) setAgentFilter(profile?.agentFilters?.[activeAgent] ?? null);
        return undefined;
      })
      .catch(() => {
        if (alive) setAgentFilter(null);
      });
    return () => {
      alive = false;
    };
  }, [root, activeAgent, activeProfileId]);

  useBudgetAlerts({
    root,
    workspaceId: workspace.id,
    workspaceName: workspace.name,
    cost: stats?.cost ?? null,
    budget: monthlyBudget,
    timeZone,
  });

  const modelEntry = session?.model
    ? (models.find(
        (entry) =>
          entry.providerID === session.model?.providerID && entry.modelID === session.model?.id,
      ) ?? null)
    : null;

  const contextRatio = useMemo(
    () => computeContextRatio(session, modelEntry?.limit?.context),
    [session, modelEntry],
  );

  const cacheRatio = useMemo(() => computeCacheRatio(session), [session]);

  const usageActivity = useMemo(() => activityBars(stats?.activity ?? []), [stats]);
  const usageModels = useMemo(() => sortModelUsage(stats?.models ?? []), [stats]);
  const budgetState = budgetLevel(stats?.cost ?? 0, monthlyBudget);
  const budgetShare = budgetRatio(stats?.cost ?? 0, monthlyBudget);
  const modelNames = useMemo(() => {
    const names = new Map<string, string>();
    for (const model of models) {
      const id = model.modelID ?? model.id;
      names.set(`${model.providerID}/${id}`, model.name);
    }
    return names;
  }, [models]);

  const mcpNames = useMemo(
    () => [...workspace.mcpNames].sort((a, b) => a.localeCompare(b)),
    [workspace.mcpNames],
  );

  const activeSkills = useMemo(
    () => [...workspace.skills].sort((a, b) => a.id.localeCompare(b.id)),
    [workspace.skills],
  );

  const enabledMcps = mcpNames.filter((name) => !workspace.disabledMcps.includes(name));
  const enabledSkills = activeSkills.filter(
    (skill) => !workspace.disabledSkills.includes(skill.id),
  );
  // El recorte del perfil es por agente; el panel enseña lo que ve el agente de
  // la sesión abierta, no solo la base del worktree.
  const skillAllowed = (id: string) => !agentFilter?.skills || agentFilter.skills.includes(id);
  const mcpAllowed = (name: string) => !agentFilter?.mcps || agentFilter.mcps.includes(name);
  const visibleMcps = enabledMcps.filter(mcpAllowed);
  const visibleSkills = enabledSkills.filter((skill) => skillAllowed(skill.id));

  async function saveDisabled(disabledMcps: string[], disabledSkills: string[]) {
    const outcome = await root.workspaces.setDisabled({
      id: workspace.id,
      disabledMcps,
      disabledSkills,
    });
    onUpdated(outcome.workspace, outcome.warnings);
    await client.location.reload().catch(() => undefined);
    await refresh();
  }

  async function toggleMcp(name: string, enabled: boolean) {
    setSavingMcp(name);
    setError(null);
    try {
      const disabled = enabled
        ? workspace.disabledMcps.filter((item) => item !== name)
        : [...workspace.disabledMcps, name];
      await saveDisabled(disabled, workspace.disabledSkills);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setSavingMcp(null);
    }
  }

  /** Conecta o desconecta en caliente; no reescribe config ni recarga la location. */
  async function toggleMcpRuntime(name: string, action: "connect" | "disconnect") {
    setSavingMcp(name);
    setError(null);
    try {
      if (action === "connect") await client.mcp.connect({ server: name, location });
      else await client.mcp.disconnect({ server: name, location });
    } catch (err) {
      setError(errorText(err));
    } finally {
      await refreshMcp();
      setSavingMcp(null);
    }
  }
  async function toggleSkill(skill: SkillRef, enabled: boolean) {
    setSavingSkill(skill.id);
    setError(null);
    try {
      const disabled = enabled
        ? workspace.disabledSkills.filter((item) => item !== skill.id)
        : [...workspace.disabledSkills, skill.id];
      await saveDisabled(workspace.disabledMcps, disabled);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setSavingSkill(null);
    }
  }

  /** Guarda el recorte del agente en su perfil y lo aplica al worktree abierto. */
  async function saveAgentFilter(next: AgentFilter | null) {
    const agent = activeAgent;
    const profileId = activeProfileId;
    if (!agent || !profileId) return;
    setError(null);
    try {
      const profiles = await root.profiles.list();
      const profile = profiles.find((item) => item.id === profileId);
      if (!profile) throw new Error(`El perfil '${profileId}' ya no existe.`);
      const filters = { ...(profile.agentFilters ?? {}) };
      if (next === null || (next.skills === undefined && next.mcps === undefined)) {
        delete filters[agent];
      } else {
        filters[agent] = next;
      }
      await root.profiles.save({ ...profile, agentFilters: filters });
      await root.workspaces.startProfile(workspace.id, profileId);
      setAgentFilter(next);
    } catch (err) {
      setError(errorText(err));
    }
  }

  async function setSkillVisible(skill: SkillRef, visible: boolean) {
    const base = activeSkills.map((item) => item.id);
    const current = agentFilter?.skills ?? base;
    const next = visible
      ? [...new Set([...current, skill.id])]
      : current.filter((id) => id !== skill.id);
    const skills =
      next.length === base.length && base.every((id) => next.includes(id)) ? undefined : next;
    await saveAgentFilter({ ...(agentFilter ?? {}), skills });
  }

  async function setMcpVisible(name: string, visible: boolean) {
    const base = mcpNames;
    const current = agentFilter?.mcps ?? base;
    const next = visible
      ? [...new Set([...current, name])]
      : current.filter((item) => item !== name);
    const mcps =
      next.length === base.length && base.every((item) => next.includes(item)) ? undefined : next;
    await saveAgentFilter({ ...(agentFilter ?? {}), mcps });
  }

  const folder = workspace.projectPath.split("/").filter(Boolean).pop() ?? workspace.projectPath;
  const system = resources?.system;
  const budgets = usage?.budgets ?? [];
  const hasUsage = Boolean(usage?.go || budgets.length > 0);

  function mcpRow(name: string) {
    const baseEnabled = !workspace.disabledMcps.includes(name);
    const allowed = mcpAllowed(name);
    const visible = baseEnabled && allowed;
    const canToggleAgent = Boolean(activeAgent);
    const status = statuses[name];
    const state = status?.state ?? "unknown";
    const action = mcpAction(state);
    const mcpError = readableMcpError(status?.error);

    async function onToggle() {
      if (!canToggleAgent) {
        await toggleMcp(name, !baseEnabled);
        return;
      }
      if (!baseEnabled) await toggleMcp(name, true);
      if (!allowed) await setMcpVisible(name, true);
      else if (baseEnabled) await setMcpVisible(name, false);
    }

    return (
      <div className="inspector-mcp-row" key={name}>
        <div className="inspector-switch-row">
          <button
            type="button"
            role="switch"
            aria-checked={visible}
            aria-label={
              canToggleAgent
                ? `${visible ? "Ocultar" : "Mostrar"} ${name} a ${activeAgent}`
                : `${visible ? "Desactivar" : "Activar"} ${name}`
            }
            className={`switch ${visible ? "on" : ""}`}
            disabled={savingMcp !== null}
            onClick={() => void onToggle()}
          >
            <span />
          </button>
          <span className="inspector-switch-label" title={status?.title ?? name}>
            {name}
          </span>
          <span className={`mcp-status ${state}`} title={mcpStateLabel(state)}>
            {mcpStateLabel(state)}
          </span>
          {canToggleAgent && !allowed && (
            <span className="muted small-text">oculta para {activeAgent}</span>
          )}
          {baseEnabled && (
            <button
              type="button"
              className="ghost mcp-action"
              disabled={savingMcp !== null}
              title={
                action === "connect"
                  ? `Conectar ${name} sin reaplicar el perfil`
                  : `Desconectar ${name} sin borrar su configuración`
              }
              onClick={() => void toggleMcpRuntime(name, action)}
            >
              {action === "connect"
                ? state === "failed"
                  ? "Reintentar"
                  : "Conectar"
                : "Desconectar"}
            </button>
          )}
        </div>
        {mcpError && (
          <p className="mcp-error" title={status?.error}>
            {mcpError}
          </p>
        )}
      </div>
    );
  }

  function usageModelName(model: { providerID: string; id: string }) {
    return modelNames.get(usageModelKey(model)) ?? usageModelKey(model);
  }

  function skillRow(skill: SkillRef) {
    const baseEnabled = !workspace.disabledSkills.includes(skill.id);
    const allowed = skillAllowed(skill.id);
    const visible = baseEnabled && allowed;
    const canToggleAgent = Boolean(activeAgent);

    async function onToggle() {
      if (!canToggleAgent) {
        await toggleSkill(skill, !baseEnabled);
        return;
      }
      if (!baseEnabled) await toggleSkill(skill, true);
      if (!allowed) await setSkillVisible(skill, true);
      else if (baseEnabled) await setSkillVisible(skill, false);
    }

    return (
      <div className="inspector-switch-row" key={skill.id}>
        <button
          type="button"
          role="switch"
          aria-checked={visible}
          aria-label={
            canToggleAgent
              ? `${visible ? "Ocultar" : "Mostrar"} ${skill.id} a ${activeAgent}`
              : `${visible ? "Desactivar" : "Activar"} ${skill.id}`
          }
          className={`switch ${visible ? "on" : ""}`}
          disabled={savingSkill !== null}
          onClick={() => void onToggle()}
        >
          <span />
        </button>
        <span className="inspector-switch-label" title={skill.path}>
          {skill.id}
        </span>
        {canToggleAgent && !allowed && (
          <span className="muted small-text">oculta para {activeAgent}</span>
        )}
      </div>
    );
  }

  return (
    <div className="inspector">
      {tab === "contexto" ? (
        <ContextPanel
          key={sessionId ?? "sin-sesion"}
          sessionId={sessionId}
          usage={contextUsage}
          error={contextError}
          raw={contextRaw}
          rawLoading={contextRawLoading}
          rawError={contextRawError}
          onLoadRaw={loadContextRaw}
        />
      ) : tab === "cambios" ? (
        <ChangesPanel
          client={client}
          workspace={workspace}
          sessionId={sessionId}
          git={root.git}
          pullRequests={root.pullRequests}
          confirm={root.confirm}
        />
      ) : tab === "ficheros" ? (
        <FilesPanel client={client} workspace={workspace} />
      ) : tab === "logs" ? (
        <SessionLogsPanel client={client} sessionId={sessionId} />
      ) : tab === "media" ? (
        <MediaPanel client={client} workspace={workspace} sessionId={sessionId} />
      ) : (
        <div className="inspector-body">
          {error && <div className="inline-error small-text">{error}</div>}

          <section className="inspector-section">
            <h3>Sesión</h3>
            {session ? (
              <>
                <div className="inspector-line">
                  <span>Contexto</span>
                  <span className="inspector-value">
                    {contextRatio === null ? "—" : formatPercent(contextRatio * 100)}
                  </span>
                </div>
                <Bar ratio={contextRatio} />
                <Line
                  label="Acierto de caché"
                  value={cacheRatio === null ? "—" : formatPercent(cacheRatio * 100)}
                />
                <Line
                  label="Tokens"
                  value={`${formatTokens(session.input)} in · ${formatTokens(session.output)} out`}
                />
                <Line label="Coste" value={formatCost(session.cost)} />
                {modelEntry && (
                  <p
                    className="inspector-note"
                    title={`${modelEntry.providerID}/${modelEntry.modelID}`}
                  >
                    {modelEntry.name ?? modelEntry.modelID}
                  </p>
                )}
              </>
            ) : (
              <p className="inspector-empty">Sin actividad todavía.</p>
            )}
          </section>

          <section className="inspector-section">
            <h3>Proyecto</h3>
            <div className="inspector-line">
              <span className="inspector-strong" title={workspace.projectPath}>
                {folder}
              </span>
              {project?.branch && <span className="inspector-tag">⎇ {project.branch}</span>}
            </div>
            <div className="inspector-line">
              <span>
                {project
                  ? `${project.files} ${project.files === 1 ? "archivo" : "archivos"} modificados`
                  : "Sin datos de git"}
              </span>
              {project && project.files > 0 && (
                <span className="inspector-value">
                  <span className="inspector-add">+{project.additions}</span>{" "}
                  <span className="inspector-del">−{project.deletions}</span>
                </span>
              )}
            </div>
          </section>

          <section className="inspector-section">
            <h3>
              Consumo del workspace
              <span className="inspector-count">
                {usageRange === "7d" ? "7 días" : usageRange === "30d" ? "30 días" : "total"}
              </span>
            </h3>
            <fieldset className="usage-range">
              <legend className="sr-only">Rango de consumo</legend>
              {(
                [
                  ["7d", "7 días"],
                  ["30d", "30 días"],
                  ["total", "Total"],
                ] as const
              ).map(([id, label]) => (
                <button
                  type="button"
                  key={id}
                  aria-pressed={usageRange === id}
                  className={usageRange === id ? "active" : ""}
                  onClick={() => setUsageRange(id)}
                >
                  {label}
                </button>
              ))}
            </fieldset>
            {stats ? (
              <>
                <div className="usage-total">
                  <span className="usage-total-value">{formatCost(stats.cost)}</span>
                  <span className="inspector-muted">coste del rango</span>
                </div>
                <Line
                  label="Tokens"
                  value={`${formatTokens(stats.tokens.input)} in · ${formatTokens(stats.tokens.output)} out`}
                />
                <Line
                  label="Caché"
                  value={`${formatTokens(stats.tokens.cache.read)} lectura · ${formatTokens(
                    stats.tokens.cache.write,
                  )} escritura`}
                />
                {stats.tokens.reasoning > 0 && (
                  <Line label="Razonamiento" value={formatTokens(stats.tokens.reasoning)} />
                )}
                <Line
                  label="Actividad"
                  value={`${formatCount(stats.sessions)} sesiones · ${formatCount(
                    stats.prompts,
                  )} prompts`}
                />
                {(stats.steps > 0 || stats.subagents > 0) && (
                  <Line
                    label="Trabajo"
                    value={`${formatCount(stats.steps)} pasos${
                      stats.subagents > 0 ? ` · ${formatCount(stats.subagents)} subagentes` : ""
                    }`}
                  />
                )}
                <Line
                  label="Días activos"
                  value={`${formatCount(stats.activeDays)} · racha ${formatCount(stats.streak)}`}
                />

                {usageActivity.length > 0 && (
                  <div className="usage-activity">
                    <div className="inspector-subhead">
                      <span>Actividad por día</span>
                      <span className="inspector-muted">pasos</span>
                    </div>
                    {usageActivity.map((day) => (
                      <div
                        className="usage-activity-row"
                        key={day.date}
                        title={`${day.date}: ${formatCount(day.steps)} pasos`}
                      >
                        <span className="usage-activity-day">{formatActivityDay(day.date)}</span>
                        <div className="inspector-bar">
                          <span style={{ width: `${Math.round(day.ratio * 100)}%` }} />
                        </div>
                        <span className="usage-activity-count">{formatCount(day.steps)}</span>
                      </div>
                    ))}
                  </div>
                )}

                {usageModels.length > 0 && (
                  <div className="usage-models">
                    <div className="inspector-subhead">
                      <span>Por modelo</span>
                      <span className="inspector-muted">coste</span>
                    </div>
                    {usageModels.map((entry) => {
                      const peak = usageModels[0]?.cost ?? 0;
                      return (
                        <div className="usage-model" key={usageModelKey(entry.model)}>
                          <div className="inspector-line">
                            <span title={usageModelKey(entry.model)}>
                              {usageModelName(entry.model)}
                            </span>
                            <span className="inspector-value">{formatCost(entry.cost)}</span>
                          </div>
                          <div className="inspector-bar">
                            <span
                              style={{
                                width: `${peak > 0 ? Math.min(100, (entry.cost / peak) * 100) : 0}%`,
                              }}
                            />
                          </div>
                          <span className="inspector-muted">
                            {formatCount(entry.steps)} pasos ·{" "}
                            {formatTokens(totalTokens(entry.tokens))} tokens
                          </span>
                        </div>
                      );
                    })}
                  </div>
                )}

                {monthlyBudget !== null && (
                  <div className={`usage-budget ${budgetState ?? "ok"}`}>
                    <Line
                      label="Presupuesto mensual"
                      value={`${formatCost(stats.cost)} de ${formatCost(monthlyBudget)}`}
                    />
                    <Bar ratio={budgetShare} />
                    {budgetState === "over" && (
                      <p className="usage-budget-alert">Has superado el presupuesto mensual.</p>
                    )}
                    {budgetState === "warning" && (
                      <p className="usage-budget-warning">Te acercas al presupuesto mensual.</p>
                    )}
                  </div>
                )}
              </>
            ) : (
              <p className="inspector-empty">{statsError ?? "Sin datos de consumo todavía."}</p>
            )}
          </section>

          {hasUsage && (
            <section className="inspector-section">
              <h3>Límites del proveedor</h3>
              {usage?.go?.rolling && (
                <>
                  <div className="inspector-line">
                    <span>5 h</span>
                    <span className="inspector-value">
                      {formatPercent(usage.go.rolling.percent)}{" "}
                      <span className="inspector-muted">
                        {resetText(usage.go.rolling.resetsAt)}
                      </span>
                    </span>
                  </div>
                  <Bar ratio={usage.go.rolling.percent / 100} />
                </>
              )}
              {usage?.go?.weekly && (
                <>
                  <div className="inspector-line">
                    <span>Semanal</span>
                    <span className="inspector-value">
                      {formatPercent(usage.go.weekly.percent)}{" "}
                      <span className="inspector-muted">{resetText(usage.go.weekly.resetsAt)}</span>
                    </span>
                  </div>
                  <Bar ratio={usage.go.weekly.percent / 100} />
                </>
              )}
              {usage?.go?.monthly && (
                <>
                  <div className="inspector-line">
                    <span>Mensual</span>
                    <span className="inspector-value">
                      {formatPercent(usage.go.monthly.percent)}{" "}
                      <span className="inspector-muted">
                        {resetText(usage.go.monthly.resetsAt)}
                      </span>
                    </span>
                  </div>
                  <Bar ratio={usage.go.monthly.percent / 100} />
                </>
              )}
              {budgets.map((budget) => {
                const ratio = budget.limit > 0 ? budget.spent / budget.limit : null;
                return (
                  <div key={budget.id}>
                    <Line
                      label="Saldo"
                      value={formatCost(Math.max(0, budget.limit - budget.spent))}
                    />
                    <Bar ratio={ratio} />
                  </div>
                );
              })}
            </section>
          )}

          <section className="inspector-section">
            <h3>Fuentes</h3>
            <Line label="Habilidades" value={`${visibleSkills.length}/${activeSkills.length}`} />
            <Line label="Servidores MCP" value={`${visibleMcps.length}/${mcpNames.length}`} />
            <Line label="Agentes" value={String(workspace.agents.length)} />
            <Line label="Plugins" value={String(workspace.plugins.length)} />
          </section>

          <section className="inspector-section">
            <h3>
              MCP
              <span className="inspector-count">
                {visibleMcps.length}/{mcpNames.length}
              </span>
            </h3>
            {mcpNames.length === 0 && (
              <p className="inspector-empty">
                Ningún MCP en este workspace. Se añaden desde Ajustes o desde el perfil.
              </p>
            )}
            {mcpNames.map((name) => mcpRow(name))}
          </section>

          <section className="inspector-section">
            <h3>
              Skills
              <span className="inspector-count">
                {visibleSkills.length}/{activeSkills.length}
              </span>
            </h3>
            {activeSkills.length === 0 && (
              <p className="inspector-empty">
                Ninguna skill en este workspace. Se añaden desde Ajustes o desde el perfil.
              </p>
            )}
            {activeSkills.map((skill) => skillRow(skill))}
          </section>

          {system && (
            <section className="inspector-section">
              <h3>Recursos</h3>
              {resources?.app && (
                <Line
                  label="App"
                  value={`${formatBytes(resources.app.memoryBytes)} · ${
                    system.memoryTotalBytes > 0
                      ? formatPercent((resources.app.memoryBytes / system.memoryTotalBytes) * 100)
                      : "—"
                  }`}
                />
              )}
              {resources?.workspace && (
                <Line
                  label="opencode"
                  value={`${formatBytes(resources.workspace.memoryBytes)} · ${formatPercent(
                    resources.workspace.cpuPercent,
                  )} CPU`}
                />
              )}
              <div className="inspector-line">
                <span>CPU</span>
                <span className="inspector-value">{formatPercent(system.cpuPercent)}</span>
              </div>
              <Bar ratio={system.cpuPercent / 100} />
              <Line
                label="Memoria"
                value={`${formatBytes(system.memoryUsedBytes)} / ${formatBytes(system.memoryTotalBytes)}`}
              />
              <Bar
                ratio={
                  system.memoryTotalBytes > 0
                    ? system.memoryUsedBytes / system.memoryTotalBytes
                    : null
                }
              />
            </section>
          )}
        </div>
      )}
    </div>
  );
}
