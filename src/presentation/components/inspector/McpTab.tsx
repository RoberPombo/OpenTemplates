/** Secciones de fuentes, MCPs y skills del Inspector con sus interruptores. */
import {
  mcpAction,
  mcpStateLabel,
  readableMcpError,
  type McpServerStatus,
} from "../../../domain/chat/mcp";
import type { InspectorAccessState } from "../../hooks/useInspectorAccess";
import type { SkillRef, Workspace } from "../../../types";
import { Line } from "./shared";

type Props = {
  workspace: Workspace;
  access: InspectorAccessState;
  statuses: Record<string, McpServerStatus>;
  activeAgent: string | null;
};

export function McpTab({ workspace, access, statuses, activeAgent }: Props) {
  const {
    agentFilter,
    savingMcp,
    savingSkill,
    mcpNames,
    activeSkills,
    visibleMcps,
    visibleSkills,
    toggleMcp,
    toggleMcpRuntime,
    toggleSkill,
    setSkillVisible,
    setMcpVisible,
  } = access;

  const skillAllowed = (id: string) => !agentFilter?.skills || agentFilter.skills.includes(id);
  const mcpAllowed = (name: string) => !agentFilter?.mcps || agentFilter.mcps.includes(name);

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
    <>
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
    </>
  );
}
