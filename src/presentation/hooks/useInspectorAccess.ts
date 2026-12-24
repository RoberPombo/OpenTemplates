/**
 * Acciones y derivados de acceso del Inspector: activar/ocultar MCPs y skills
 * en el workspace, recorte por agente del perfil y recarga tras guardar.
 */
import { useEffect, useMemo, useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { errorText } from "../../domain/shared";
import type { AgentFilter, SkillRef, Workspace } from "../../types";

type Input = {
  root: CompositionRoot;
  client: ChatServer;
  workspace: Workspace;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  location: { directory: string };
  refresh: () => Promise<void>;
  refreshMcp: () => Promise<void>;
  activeAgent: string | null;
  activeProfileId: string | null;
};

export function useInspectorAccess({
  root,
  client,
  workspace,
  onUpdated,
  location,
  refresh,
  refreshMcp,
  activeAgent,
  activeProfileId,
}: Input) {
  const [savingMcp, setSavingMcp] = useState<string | null>(null);
  const [savingSkill, setSavingSkill] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [agentFilter, setAgentFilter] = useState<AgentFilter | null>(null);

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

  return {
    error,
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
  };
}

export type InspectorAccessState = ReturnType<typeof useInspectorAccess>;
