import { useMemo, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { useBudgetAlerts } from "../hooks/useBudgetAlerts";
import { useInspectorAccess } from "../hooks/useInspectorAccess";
import { useInspectorData } from "../hooks/useInspectorData";
import {
  cacheRatio as computeCacheRatio,
  contextRatio as computeContextRatio,
  type UsageRange,
} from "../../domain/chat/usage";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { ServerInfo, Workspace } from "../../types";
import { ChangesPanel } from "./ChangesPanel";
import { FilesPanel } from "./FilesPanel";
import { MediaPanel } from "./MediaPanel";
import { SessionLogsPanel } from "./SessionLogsPanel";
import { ContextTab } from "./inspector/ContextTab";
import { McpTab } from "./inspector/McpTab";
import { ResourcesTab } from "./inspector/ResourcesTab";
import { SessionTab } from "./inspector/SessionTab";
import { UsageTab } from "./inspector/UsageTab";

export type InspectorTab = "resumen" | "contexto" | "cambios" | "ficheros" | "logs" | "media";

type Props = {
  workspace: Workspace;
  client: ChatServer;
  server: ServerInfo;
  sessionId: string | null;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  tab?: InspectorTab;
};

export function Inspector({
  workspace,
  client,
  server,
  sessionId,
  onUpdated,
  tab = "resumen",
}: Props) {
  const root = useAppContext();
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

  const activeAgent = identity?.agent ?? null;
  const activeProfileId = identity?.profileId ?? workspace.profileId ?? null;

  useBudgetAlerts({
    root,
    workspaceId: workspace.id,
    workspaceName: workspace.name,
    cost: stats?.cost ?? null,
    budget: monthlyBudget,
    timeZone,
  });

  const access = useInspectorAccess({
    root,
    client,
    workspace,
    onUpdated,
    location,
    refresh,
    refreshMcp,
    activeAgent,
    activeProfileId,
  });

  const sessionModel = session?.model ?? null;
  const modelEntry = useMemo(
    () =>
      sessionModel
        ? (models.find(
            (entry) =>
              entry.providerID === sessionModel.providerID && entry.modelID === sessionModel.id,
          ) ?? null)
        : null,
    [models, sessionModel],
  );

  const contextRatio = useMemo(
    () => computeContextRatio(session, modelEntry?.limit?.context),
    [session, modelEntry],
  );
  const cacheRatio = useMemo(() => computeCacheRatio(session), [session]);

  const modelNames = useMemo(() => {
    const names = new Map<string, string>();
    for (const model of models) {
      const id = model.modelID ?? model.id;
      names.set(`${model.providerID}/${id}`, model.name);
    }
    return names;
  }, [models]);

  const folder = workspace.projectPath.split("/").filter(Boolean).pop() ?? workspace.projectPath;

  return (
    <div className="inspector">
      {tab === "contexto" ? (
        <ContextTab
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
          {access.error && <div className="inline-error small-text">{access.error}</div>}

          <SessionTab
            session={session}
            project={project}
            modelEntry={modelEntry}
            folder={folder}
            workspace={workspace}
            contextRatio={contextRatio}
            cacheRatio={cacheRatio}
          />
          <UsageTab
            stats={stats}
            statsError={statsError}
            usage={usage}
            usageRange={usageRange}
            onUsageRangeChange={setUsageRange}
            monthlyBudget={monthlyBudget}
            modelNames={modelNames}
          />
          <McpTab
            workspace={workspace}
            access={access}
            statuses={statuses}
            activeAgent={activeAgent}
          />
          <ResourcesTab resources={resources} />
        </div>
      )}
    </div>
  );
}
