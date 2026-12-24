/** Secciones de consumo del workspace y límites del proveedor del Inspector. */
import { useMemo } from "react";
import { formatPercent } from "../../../domain/shared";
import {
  activityBars,
  budgetLevel,
  budgetRatio,
  formatActivityDay,
  formatCost,
  formatCount,
  formatTokens,
  sortModelUsage,
  totalTokens,
  usageModelKey,
  type UsageLimits,
  type UsageRange,
  type WorkspaceStats,
} from "../../../domain/chat/usage";
import { Bar, Line, resetText } from "./shared";

type Props = {
  stats: WorkspaceStats | null;
  statsError: string | null;
  usage: UsageLimits | null;
  usageRange: UsageRange;
  onUsageRangeChange: (range: UsageRange) => void;
  monthlyBudget: number | null;
  modelNames: Map<string, string>;
};

export function UsageTab({
  stats,
  statsError,
  usage,
  usageRange,
  onUsageRangeChange,
  monthlyBudget,
  modelNames,
}: Props) {
  const usageActivity = useMemo(() => activityBars(stats?.activity ?? []), [stats]);
  const usageModels = useMemo(() => sortModelUsage(stats?.models ?? []), [stats]);
  const budgetState = budgetLevel(stats?.cost ?? 0, monthlyBudget);
  const budgetShare = budgetRatio(stats?.cost ?? 0, monthlyBudget);
  const budgets = usage?.budgets ?? [];
  const hasUsage = Boolean(usage?.go || budgets.length > 0);

  function usageModelName(model: { providerID: string; id: string }) {
    return modelNames.get(usageModelKey(model)) ?? usageModelKey(model);
  }

  return (
    <>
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
              onClick={() => onUsageRangeChange(id)}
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
                        {formatCount(entry.steps)} pasos · {formatTokens(totalTokens(entry.tokens))}{" "}
                        tokens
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
                  <span className="inspector-muted">{resetText(usage.go.rolling.resetsAt)}</span>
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
                  <span className="inspector-muted">{resetText(usage.go.monthly.resetsAt)}</span>
                </span>
              </div>
              <Bar ratio={usage.go.monthly.percent / 100} />
            </>
          )}
          {budgets.map((budget) => {
            const ratio = budget.limit > 0 ? budget.spent / budget.limit : null;
            return (
              <div key={budget.id}>
                <Line label="Saldo" value={formatCost(Math.max(0, budget.limit - budget.spent))} />
                <Bar ratio={ratio} />
              </div>
            );
          })}
        </section>
      )}
    </>
  );
}
