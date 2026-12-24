/** Sección de recursos del proceso del Inspector. */
import { formatBytes, formatPercent } from "../../../domain/shared";
import type { ResourceUsage } from "../../../types";
import { Bar, Line } from "./shared";

export function ResourcesTab({ resources }: { resources: ResourceUsage | null }) {
  const system = resources?.system;
  if (!resources || !system) return null;

  return (
    <section className="inspector-section">
      <h3>Recursos</h3>
      {resources.app && (
        <Line
          label="App"
          value={`${formatBytes(resources.app.memoryBytes)} · ${
            system.memoryTotalBytes > 0
              ? formatPercent((resources.app.memoryBytes / system.memoryTotalBytes) * 100)
              : "—"
          }`}
        />
      )}
      {resources.workspace && (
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
          system.memoryTotalBytes > 0 ? system.memoryUsedBytes / system.memoryTotalBytes : null
        }
      />
    </section>
  );
}
