/** Puerto de persistencia de features. */
import type { Feature } from "../features/model";
import type {
  FeatureArtifact,
  FeatureProfileStatus,
  FeatureRunnerInfo,
} from "../features/coordinator";
import type { FeatureProvisionOutcome } from "../features/provision";
import type { FeatureDeleteOutcome, FeatureDeletePreview } from "../features/deletion";
import type { BootstrapDetection } from "../../types";

/** Capa AGENTS.md propia de la feature. */
export type FeatureAgentsScope = "global" | "root" | "target";

export interface FeatureGateway {
  list(): Promise<Feature[]>;
  /** Ficheros ignorados que parecen configuración local; solo rutas y tipo. */
  bootstrapCandidates(repoId: string): Promise<BootstrapDetection>;
  save(feature: Feature): Promise<Feature>;
  /** Plan de borrado sin efectos: worktrees, ramas y protecciones. */
  deletePreview(id: string): Promise<FeatureDeletePreview>;
  /** Limpia worktrees, ramas y carpeta. La feature solo se va si no hay errores. */
  delete(id: string, forceDirty: boolean): Promise<FeatureDeleteOutcome>;
  /** Crea los worktrees que falten; idempotente si ya existen. */
  provision(id: string): Promise<FeatureProvisionOutcome>;
  /** Artefactos compartidos de la feature. */
  artifacts(id: string): Promise<FeatureArtifact[]>;
  writeArtifact(id: string, name: string, content: string): Promise<FeatureArtifact>;
  /** Materializa el contexto de la feature y arranca su servidor. */
  startRunner(id: string, profileId: string | null): Promise<FeatureRunnerInfo>;
  /** Arranca el servidor del worktree de un paso y devuelve su contexto. */
  startStepRunner(id: string, stepId: string, profileId: string | null): Promise<FeatureRunnerInfo>;
  /** `null` si el coordinador no tiene servidor vivo. */
  runnerStatus(id: string): Promise<FeatureRunnerInfo | null>;
  /** Revisión congelada de la raíz y de cada target. */
  profileStatus(id: string): Promise<FeatureProfileStatus[]>;
  /** Actualiza la base de la raíz o de un target al perfil actual del repo. */
  updateTargetProfile(id: string, targetId: string | null): Promise<FeatureProfileStatus>;
  stopRunner(id: string): Promise<void>;
  /** Instrucciones comunes a todos los worktrees de la feature. */
  instructions(id: string): Promise<string>;
  saveInstructions(id: string, content: string): Promise<Feature>;
  /** Capa AGENTS.md de la feature: global, repo principal o un target. */
  saveAgentsLayer(
    id: string,
    scope: FeatureAgentsScope,
    targetId: string | null,
    content: string,
  ): Promise<Feature>;
}
