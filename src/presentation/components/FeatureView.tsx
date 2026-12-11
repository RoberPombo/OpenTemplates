/** Detalle de una feature: alcance, worktrees y grafo de pasos. */
import { useEffect, useState } from "react";
import type { Feature, FeatureStatus } from "../../domain/features/model";
import { featureProgress } from "../../domain/features/model";
import type {
  FeatureArtifact,
  FeatureProfileStatus,
  FeatureRunnerInfo,
} from "../../domain/features/coordinator";
import type { ProfileManifest, Subprofile } from "../../types";
import { useContextLease } from "../hooks/useContextLease";
import { CoordinatorPanel } from "./CoordinatorPanel";
import { StepSessions } from "./StepSessions";

type Props = {
  feature: Feature;
  artifacts: FeatureArtifact[];
  profiles: ProfileManifest[];
  subprofiles?: Subprofile[];
  profileStatus?: FeatureProfileStatus[];
  defaultProfileId?: string | null;
  runner: FeatureRunnerInfo | null;
  coordinatorBusy: boolean;
  busy: boolean;
  notice: string | null;
  error: string | null;
  stepRunner: FeatureRunnerInfo | null;
  openStepId: string | null;
  stepBusyId: string | null;
  onProvision: () => void;
  onSaveArtifact: (name: string, content: string) => Promise<unknown>;
  onLoadInstructions: (id: string) => Promise<string>;
  onSaveInstructions: (id: string, content: string) => Promise<unknown>;
  onSaveAgentsLayer: (
    id: string,
    scope: "global" | "root" | "target",
    targetId: string | null,
    content: string,
  ) => Promise<unknown>;
  onUpdateTargetProfile?: (id: string, targetId: string | null) => Promise<unknown>;
  onReloadArtifacts: () => Promise<unknown>;
  onLaunchCoordinator: (profileId: string | null) => Promise<unknown>;
  onStopCoordinator: () => Promise<unknown>;
  onApproveDecomposition: (content: string) => Promise<unknown>;
  onLaunchStep: (stepId: string, profileId: string | null) => Promise<unknown>;
  onFinishStep: (stepId: string) => Promise<unknown>;
  onApproveStep: (stepId: string) => Promise<unknown>;
  onCloseStepChat: () => void;
  onDelete: () => void;
  onBack: () => void;
};

const FEATURE_STATUS: Record<FeatureStatus, string> = {
  draft: "Borrador",
  confirmed: "Confirmada",
  running: "En marcha",
  blocked: "Bloqueada",
  done: "Terminada",
  failed: "Fallida",
  cancelled: "Cancelada",
};

const KIND_LABEL: Record<Feature["kind"], string> = {
  feature: "Feature",
  fix: "Fix",
  hotfix: "Hotfix",
  chore: "Chore",
};

type FeatureAgentsLayer = (
  id: string,
  scope: "global" | "root" | "target",
  targetId: string | null,
  content: string,
) => Promise<unknown>;

function FeatureAgentsLayers({
  feature,
  onSave,
}: {
  feature: Feature;
  onSave: FeatureAgentsLayer;
}) {
  const [globalText, setGlobalText] = useState(feature.globalInstructions ?? "");
  const [rootText, setRootText] = useState(feature.root?.instructions ?? "");
  const [targetTexts, setTargetTexts] = useState<Record<string, string>>(() =>
    Object.fromEntries(feature.targets.map((target) => [target.id, target.instructions ?? ""])),
  );
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function save() {
    setSaving(true);
    setError(null);
    setSaved(false);
    try {
      await onSave(feature.id, "global", null, globalText);
      if (feature.root) await onSave(feature.id, "root", null, rootText);
      for (const target of feature.targets) {
        await onSave(feature.id, "target", target.id, targetTexts[target.id] ?? "");
      }
      setSaved(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="feature-panel">
      <div className="section-head">
        <h3>Reglas de la plantilla</h3>
        <span className="muted small-text">global, repo principal y subrepos</span>
      </div>
      <label className="field" htmlFor={`feature-global-agents-${feature.id}`}>
        <span>AGENTS.md global</span>
        <textarea
          id={`feature-global-agents-${feature.id}`}
          className="text-area"
          rows={3}
          value={globalText}
          placeholder="Reglas globales para esta feature; se suman a las del perfil y a las globales de la máquina…"
          onChange={(event) => {
            setGlobalText(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      {feature.root && (
        <label className="field" htmlFor={`feature-root-agents-${feature.id}`}>
          <span>AGENTS.md del repo principal · {feature.root.name}</span>
          <textarea
            id={`feature-root-agents-${feature.id}`}
            className="text-area"
            rows={3}
            value={rootText}
            placeholder="Reglas para la raíz de esta feature; se suman a las del perfil del repo…"
            onChange={(event) => {
              setRootText(event.target.value);
              setSaved(false);
            }}
          />
        </label>
      )}
      {feature.targets.map((target) => (
        <label
          className="field"
          htmlFor={`feature-target-agents-${feature.id}-${target.id}`}
          key={target.id}
        >
          <span>AGENTS.md del repo/subrepo · {target.name}</span>
          <textarea
            id={`feature-target-agents-${feature.id}-${target.id}`}
            className="text-area"
            rows={3}
            value={targetTexts[target.id] ?? ""}
            placeholder="Reglas para este repo/subrepo; se suman a las de su subperfil…"
            onChange={(event) => {
              setTargetTexts((prev) => ({ ...prev, [target.id]: event.target.value }));
              setSaved(false);
            }}
          />
        </label>
      ))}
      <div className="row">
        <button className="primary" onClick={() => void save()} disabled={saving}>
          {saving ? "Guardando…" : "Guardar reglas"}
        </button>
        {saved && <span className="muted small-text">Guardadas.</span>}
      </div>
      {error && <div className="inline-error">{error}</div>}
      <p className="muted small-text">
        Estas capas van al AGENTS.md combinado de los worktrees de la feature. No escriben el
        AGENTS.md global ni los del repo/subrepos: el resto del equipo no las ve.
      </p>
    </section>
  );
}

function FeatureInstructions({
  feature,
  onLoad,
  onSave,
}: {
  feature: Feature;
  onLoad: (id: string) => Promise<string>;
  onSave: (id: string, content: string) => Promise<unknown>;
}) {
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void onLoad(feature.id)
      .then((value) => {
        if (alive) setText(value);
        return undefined;
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [onLoad, feature.id]);

  async function save() {
    setSaving(true);
    setError(null);
    try {
      await onSave(feature.id, text);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="feature-panel">
      <div className="section-head">
        <h3>Instrucciones del worktree</h3>
        <span className="muted small-text">comunes a la raíz y a los targets</span>
      </div>
      <textarea
        className="text-area"
        rows={5}
        value={text}
        placeholder="Hechos y reglas de esta feature; se añaden al AGENTS.md de cada worktree…"
        onChange={(event) => setText(event.target.value)}
      />
      <div className="row">
        <button className="ghost" onClick={() => void save()} disabled={saving}>
          {saving ? "Guardando…" : "Guardar instrucciones"}
        </button>
      </div>
      {error && <div className="inline-error">{error}</div>}
      <p className="muted small-text">
        Cambian la huella de cada worktree; se aplican al reiniciar el coordinador o el paso.
      </p>
    </section>
  );
}

export function FeatureView({
  feature,
  artifacts,
  profiles,
  subprofiles = [],
  profileStatus = [],
  defaultProfileId,
  runner,
  coordinatorBusy,
  busy,
  notice,
  error,
  stepRunner,
  openStepId,
  stepBusyId,
  onProvision,
  onSaveArtifact,
  onLoadInstructions,
  onSaveInstructions,
  onSaveAgentsLayer,
  onUpdateTargetProfile,
  onReloadArtifacts,
  onLaunchCoordinator,
  onStopCoordinator,
  onApproveDecomposition,
  onLaunchStep,
  onFinishStep,
  onApproveStep,
  onCloseStepChat,
  onDelete,
  onBack,
}: Props) {
  useContextLease(runner?.contextHash, `feature-view:${feature.id}`, "view", Boolean(runner));
  useContextLease(
    stepRunner?.contextHash,
    `feature-step:${feature.id}:${openStepId ?? "none"}`,
    "view",
    Boolean(stepRunner),
  );
  const progress = featureProgress(feature);
  const canProvision = feature.status !== "draft" && feature.status !== "done";

  return (
    <div className="feature-view">
      <header className="feature-head">
        <button className="ghost small" onClick={onBack}>
          ← Workspaces
        </button>
        <div className="feature-title">
          <h2>{feature.name}</h2>
          <div className="feature-badges">
            <span className="feature-badge">{KIND_LABEL[feature.kind]}</span>
            <span className={`feature-badge status-${feature.status}`}>
              {FEATURE_STATUS[feature.status]}
            </span>
            <span className="feature-badge muted">
              flujo {feature.flow === "fast" ? "rápido" : "completo"}
            </span>
          </div>
        </div>
        <div className="row">
          <button className="primary" disabled={busy || !canProvision} onClick={onProvision}>
            {busy ? "Preparando…" : "Preparar worktrees"}
          </button>
          <button className="ghost danger-text" onClick={onDelete}>
            Eliminar
          </button>
        </div>
      </header>

      {notice && <div className="feature-notice">{notice}</div>}
      {error && <div className="inline-error feature-error">{error}</div>}

      <p className="feature-brief-text">{feature.brief || "Sin objetivo escrito."}</p>

      <FeatureAgentsLayers key={feature.id} feature={feature} onSave={onSaveAgentsLayer} />

      <FeatureInstructions
        feature={feature}
        onLoad={onLoadInstructions}
        onSave={onSaveInstructions}
      />

      <CoordinatorPanel
        feature={feature}
        artifacts={artifacts}
        profiles={profiles}
        defaultProfileId={defaultProfileId}
        runner={runner}
        coordinatorBusy={coordinatorBusy}
        onSave={onSaveArtifact}
        onReloadArtifacts={onReloadArtifacts}
        onLaunch={onLaunchCoordinator}
        onStop={onStopCoordinator}
        onApprove={onApproveDecomposition}
      />

      <section className="feature-panel">
        <div className="section-head">
          <h3>Repos y worktrees</h3>
          <span className="muted small-text">
            {progress.done}/{progress.total} pasos
          </span>
        </div>
        <ul className="feature-targets">
          {feature.root && (
            <li>
              <span className="feature-target-name">{feature.root.name}</span>
              <span className="feature-target-meta">
                metarepo · rama {feature.root.branch} · base {feature.root.baseBranch}
              </span>
              <code className="feature-path">
                {feature.directory}/{feature.root.relativePath}
              </code>
              {profileStatus.find((item) => item.targetId === null)?.pending && (
                <button
                  className="ghost small"
                  onClick={() => void onUpdateTargetProfile?.(feature.id, null)}
                >
                  Actualizar base
                </button>
              )}
            </li>
          )}
          {feature.targets.map((target) => {
            const subprofile = subprofiles.find((item) => item.id === target.subprofileId);
            const status = profileStatus.find((item) => item.targetId === target.id);
            return (
              <li key={target.id}>
                <span className="feature-target-name">{target.name}</span>
                <span className="feature-target-meta">
                  rama {target.branch} · base {target.baseBranch} · scopes{" "}
                  {target.scopes.map((scope) => scope.path).join(", ")}
                  {subprofile ? ` · subperfil ${subprofile.name} v${subprofile.version}` : ""}
                </span>
                <code className="feature-path">
                  {feature.directory}/{target.relativePath}
                </code>
                {status?.pending && (
                  <button
                    className="ghost small"
                    onClick={() => void onUpdateTargetProfile?.(feature.id, target.id)}
                  >
                    Actualizar base
                  </button>
                )}
              </li>
            );
          })}
        </ul>
        {feature.targets.length === 0 && <p className="muted">Sin repos todavía.</p>}
      </section>

      <section className="feature-panel">
        <div className="section-head">
          <h3>Pasos</h3>
          <span className="muted small-text">{feature.directory}</span>
        </div>
        {feature.steps.length === 0 ? (
          <p className="muted">Aún no hay pasos: el flujo se genera al confirmar el alcance.</p>
        ) : (
          <StepSessions
            feature={feature}
            profiles={profiles}
            defaultProfileId={defaultProfileId}
            runner={stepRunner}
            openStepId={openStepId}
            busyStepId={stepBusyId}
            onLaunch={onLaunchStep}
            onFinish={onFinishStep}
            onApprove={onApproveStep}
            onCloseChat={onCloseStepChat}
          />
        )}
      </section>
    </div>
  );
}
