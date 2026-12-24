/** Secciones de sesión y proyecto de la pestaña Resumen del Inspector. */
import { formatPercent } from "../../../domain/shared";
import type { CatalogModel } from "../../../domain/chat/selection";
import { formatCost, formatTokens, type SessionUsage } from "../../../domain/chat/usage";
import type { Workspace } from "../../../types";
import type { InspectorProjectSummary } from "../../hooks/useInspectorData";
import { Bar, Line } from "./shared";

type Props = {
  session: SessionUsage | null;
  project: InspectorProjectSummary | null;
  modelEntry: CatalogModel | null;
  folder: string;
  workspace: Workspace;
  contextRatio: number | null;
  cacheRatio: number | null;
};

export function SessionTab({
  session,
  project,
  modelEntry,
  folder,
  workspace,
  contextRatio,
  cacheRatio,
}: Props) {
  return (
    <>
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
    </>
  );
}
