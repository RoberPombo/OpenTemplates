/** Pestañas de biblioteca del perfil: skills, plugins, MCPs y agentes. */
import type { Dispatch, SetStateAction } from "react";
import type { AssetInfo, Library, ProfileManifest } from "../../../../types";
import type { ProfileField } from "../../../hooks/useProfileDraft";
import {
  McpCatalogPicker,
  PluginCatalogPicker,
  SkillCatalogPicker,
} from "../ProfileCatalogPickers";

function AssetChecks({
  items,
  selected,
  onToggle,
}: {
  items: AssetInfo[];
  selected: string[];
  onToggle: (id: string) => void;
}) {
  if (items.length === 0) {
    return <p className="muted small-text">Nada en la biblioteca global.</p>;
  }
  return (
    <div className="check-list compact">
      {items.map((item) => {
        const checked = selected.includes(item.id);
        return (
          <label key={item.id} className={`check ${checked ? "on" : ""}`}>
            <input
              type="checkbox"
              checked={checked}
              aria-label={item.name}
              onChange={() => onToggle(item.id)}
            />
            <span className="check-main">
              <span className="check-title">
                {item.name}
                <span className="tool-chip">{item.source}</span>
              </span>
              <span className="check-sub">{item.description}</span>
            </span>
          </label>
        );
      })}
    </div>
  );
}

function AgentFilterList({
  label,
  base,
  selected,
  onChange,
}: {
  label: string;
  base: string[];
  selected: string[] | null | undefined;
  onChange: (next: string[] | undefined) => void;
}) {
  const allowed = selected ?? base;
  const toggle = (id: string) => {
    const next = allowed.includes(id) ? allowed.filter((item) => item !== id) : [...allowed, id];
    onChange(next.length === base.length ? undefined : next);
  };
  return (
    <div className="check-list compact">
      {base.map((id) => (
        <label key={id} className={`check ${allowed.includes(id) ? "on" : ""}`}>
          <input
            type="checkbox"
            checked={allowed.includes(id)}
            aria-label={`${label} ${id}`}
            onChange={() => toggle(id)}
          />
          <span className="check-title">{id}</span>
        </label>
      ))}
    </div>
  );
}

function mcpSummary(config: Record<string, unknown>) {
  if (typeof config.url === "string") return config.url;
  if (Array.isArray(config.command)) return config.command.join(" ");
  return "";
}

type DraftProps = {
  draft: ProfileManifest;
  setDraft: Dispatch<SetStateAction<ProfileManifest>>;
};

type LibraryProps = DraftProps & {
  library: Library;
  onLibraryChanged?: () => void | Promise<void>;
};

export function ProfileSkillsTab({
  draft,
  setDraft,
  library,
  onLibraryChanged,
  onToggle,
}: LibraryProps & { onToggle: (field: ProfileField, id: string) => void }) {
  return (
    <>
      <section>
        <div className="section-head">
          <h3>Skills de la biblioteca</h3>
          <span className="muted">{draft.skills.length}</span>
        </div>
        <AssetChecks
          items={library.skills}
          selected={draft.skills}
          onToggle={(id) => onToggle("skills", id)}
        />
      </section>
      <SkillCatalogPicker
        selected={draft.skills}
        onChange={(skills) => setDraft((prev) => ({ ...prev, skills }))}
        onInstalled={async () => {
          await onLibraryChanged?.();
        }}
      />
    </>
  );
}

export function ProfilePluginsTab({
  draft,
  setDraft,
  library,
  onToggle,
}: LibraryProps & { onToggle: (field: ProfileField, id: string) => void }) {
  return (
    <>
      <section>
        <div className="section-head">
          <h3>Plugins de la biblioteca</h3>
          <span className="muted">{draft.plugins.length}</span>
        </div>
        <AssetChecks
          items={library.plugins}
          selected={draft.plugins}
          onToggle={(id) => onToggle("plugins", id)}
        />
      </section>
      <PluginCatalogPicker
        selected={draft.pluginPackages ?? []}
        onChange={(pluginPackages) => setDraft((prev) => ({ ...prev, pluginPackages }))}
      />
    </>
  );
}

export function ProfileMcpsTab({
  draft,
  setDraft,
  library,
  onLibraryChanged,
  onToggleMcp,
  onToggleDirectMcp,
}: LibraryProps & {
  onToggleMcp: (name: string) => void;
  onToggleDirectMcp: (name: string) => void;
}) {
  return (
    <>
      <section>
        <div className="section-head">
          <h3>MCPs de la biblioteca</h3>
          <span className="muted">{draft.mcps.length}</span>
        </div>
        <div className="check-list compact">
          {library.mcps.map((mcp) => {
            const checked = draft.mcps.includes(mcp.name);
            const direct = checked && (draft.directMcps ?? []).includes(mcp.name);
            return (
              <div key={mcp.name} className={`check mcp-check ${checked ? "on" : ""}`}>
                <input
                  id={`profile-mcp-${mcp.name}`}
                  type="checkbox"
                  checked={checked}
                  aria-label={mcp.name}
                  onChange={() => onToggleMcp(mcp.name)}
                />
                <label className="check-main" htmlFor={`profile-mcp-${mcp.name}`}>
                  <span className="check-title">{mcp.name}</span>
                  <span className="check-sub">{mcpSummary(mcp.config)}</span>
                </label>
                {checked && (
                  <button
                    type="button"
                    className={`tool-chip mcp-codemode ${direct ? "on" : ""}`}
                    aria-label={`Code Mode de ${mcp.name}`}
                    aria-pressed={!direct}
                    title={
                      direct
                        ? "Sus tools se listan directamente"
                        : "Sus tools se usan desde execute"
                    }
                    onClick={() => onToggleDirectMcp(mcp.name)}
                  >
                    {direct ? "directo" : "execute"}
                  </button>
                )}
              </div>
            );
          })}
          {library.mcps.length === 0 && (
            <p className="muted small-text">Nada en la biblioteca global.</p>
          )}
        </div>
        <p className="muted small-text">
          Por defecto sus tools se usan desde <code>execute</code>; «directo» las lista en cada
          request.
        </p>
      </section>
      <McpCatalogPicker
        selected={draft.mcps}
        onChange={(mcps) =>
          setDraft((prev) => ({
            ...prev,
            mcps,
            directMcps: (prev.directMcps ?? []).filter((item) => mcps.includes(item)),
          }))
        }
        onInstalled={async () => {
          await onLibraryChanged?.();
        }}
      />
    </>
  );
}

export function ProfileAgentsTab({
  draft,
  library,
  onToggle,
  onSetAgentFilter,
  onResetAgentFilter,
}: DraftProps & {
  library: Library;
  onToggle: (field: ProfileField, id: string) => void;
  onSetAgentFilter: (agent: string, field: "skills" | "mcps", next: string[] | undefined) => void;
  onResetAgentFilter: (agent: string) => void;
}) {
  return (
    <>
      <section>
        <div className="section-head">
          <h3>Agentes</h3>
          <span className="muted">{draft.agents.length}</span>
        </div>
        <AssetChecks
          items={library.agents}
          selected={draft.agents}
          onToggle={(id) => onToggle("agents", id)}
        />
      </section>

      <section className="profile-agent-filters">
        <div className="section-head">
          <h3>Qué ve cada agente</h3>
          <span className="muted">sin tocar = toda la base</span>
        </div>
        {draft.agents.length === 0 ? (
          <p className="muted small-text">Elige agentes para recortar sus skills o MCPs.</p>
        ) : (
          draft.agents.map((agent) => {
            const filter = draft.agentFilters?.[agent];
            return (
              <div key={agent} className="profile-agent-filter">
                <div className="section-head">
                  <h4>{agent}</h4>
                  <button
                    type="button"
                    className="ghost small"
                    onClick={() => onResetAgentFilter(agent)}
                  >
                    Toda la base
                  </button>
                </div>
                <div className="profile-agent-lists">
                  <div>
                    <span className="muted small-text">Skills</span>
                    <AgentFilterList
                      label="skills"
                      base={draft.skills}
                      selected={filter?.skills}
                      onChange={(next) => onSetAgentFilter(agent, "skills", next)}
                    />
                  </div>
                  <div>
                    <span className="muted small-text">MCPs</span>
                    <AgentFilterList
                      label="mcps"
                      base={draft.mcps}
                      selected={filter?.mcps}
                      onChange={(next) => onSetAgentFilter(agent, "mcps", next)}
                    />
                  </div>
                </div>
              </div>
            );
          })
        )}
      </section>
    </>
  );
}
