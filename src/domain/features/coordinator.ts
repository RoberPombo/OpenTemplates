/**
 * Encargo del coordinador y plantilla de descomposición. El coordinador es una
 * sesión que solo produce contenido; la app ejecuta. Aquí vive el contrato para
 * que la sesión no tenga que adivinarlo y para poder previsualizarlo en la UI.
 */
import type { Feature } from "./model";
import type { ServerInfo } from "../../types";
import { DECOMPOSITION_BLOCK } from "./decomposition";
import { resolveStepProfile } from "./steps";

export type FeatureArtifact = {
  name: string;
  content: string;
};

/** Contexto y servidor efímero del coordinador; no es un workspace. */
export type FeatureRunnerInfo = {
  featureId: string;
  profileId: string | null;
  directory: string;
  contextHash: string;
  server: ServerInfo;
  warnings: string[];
};

/** Revisión congelada de un worktree frente al perfil del repo y su subperfil. */
export type FeatureProfileStatus = {
  targetId: string | null;
  name: string;
  profileId: string | null;
  currentRevision: number | null;
  frozenRevision: number | null;
  subprofileId: string | null;
  subprofileCurrent: number | null;
  subprofileFrozen: number | null;
  pending: boolean;
};

export type CoordinatorProfile = { id: string; name: string };

/** Identificador de la "sesión" sintética que pinta el chat del coordinador. */
export function coordinatorWorkspaceId(featureId: string): string {
  return `feature:${featureId}`;
}

export function coordinatorScope(): string {
  return "coordinator";
}

/**
 * Perfil del coordinador: el del paso si ya está fijado, luego el que se llama
 * coordinador, luego el perfil por defecto de la app y, si no hay nada, el
 * primero. La UI puede cambiarlo antes de lanzar; la sesión usa ese contexto.
 */
export function coordinatorProfileId(
  feature: Feature,
  profiles: CoordinatorProfile[],
  defaultProfileId?: string | null,
): string | null {
  const coordinate = feature.steps.find((step) => step.type === "coordinate");
  if (coordinate) return resolveStepProfile(coordinate, profiles, defaultProfileId);
  const exists = (id: string | null | undefined) =>
    Boolean(id && profiles.some((profile) => profile.id === id));
  const named = profiles.find((profile) =>
    /coordinador|coordinator/i.test(`${profile.id} ${profile.name}`),
  );
  if (named) return named.id;
  if (exists(defaultProfileId)) return defaultProfileId!;
  return profiles[0]?.id ?? null;
}

export const BRIEF_FILE = "BRIEF.md";
export const DECOMPOSITION_FILE = "DECOMPOSITION.md";
export const NOTES_FILE = "NOTES.md";

function targetLine(feature: Feature): string[] {
  const lines: string[] = [];
  if (feature.root) {
    lines.push(
      `- Metarepo ${feature.root.name}: ${feature.directory}/${feature.root.relativePath}` +
        ` · rama ${feature.root.branch} · base ${feature.root.baseBranch}`,
    );
  }
  for (const target of feature.targets) {
    lines.push(
      `- ${target.name} (targetId: ${target.id}): ${feature.directory}/${target.relativePath}` +
        ` · scopes ${target.scopes.map((scope) => scope.path).join(", ")}` +
        ` · rama ${target.branch} · base ${target.baseBranch}`,
    );
  }
  return lines;
}

/** Encargo completo para la sesión del coordinador; `null` en flujos rápidos. */
export function coordinatorPrompt(feature: Feature): string | null {
  if (feature.flow === "fast") return null;

  const lines = [
    `Eres el coordinador de la feature «${feature.name}» (${feature.id}).`,
    "",
    "No editas código, no haces commit ni push y no creas sesiones.",
    "Solo decides contenido: alcance, orden y riesgos. La app ejecuta los pasos.",
    "No ejecutes comandos shell, tests ni herramientas de navegación: no leas ni explores",
    "el código del worktree. Esa investigación es del paso recon. Tu única acción es",
    "escribir o editar DECOMPOSITION.md en la ruta indicada y terminar.",
    "",
    "## Objetivo",
    feature.brief.trim() || "(sin brief)",
  ];

  if (feature.issue) {
    lines.push(
      "",
      `Issue: #${feature.issue.number} — ${feature.issue.title}` +
        (feature.issue.url ? `\n${feature.issue.url}` : ""),
    );
  }

  lines.push("", "## Repos y scopes", ...targetLine(feature));
  lines.push(
    "",
    `## Entregable: ${DECOMPOSITION_FILE}`,
    `Escribe el artefacto con la herramienta de escritura en: ${feature.directory}/${DECOMPOSITION_FILE}`,
    "Usa esta plantilla tal cual y rellena solo las secciones; la propuesta final",
    "ya incluye los targetId y scopes actuales:",
    "",
    decompositionTemplate(feature),
    "",
    "`requestTargets` crea el worktree de un repo que faltaba; `proposeSteps` fija",
    "los scopes de cada target. La app expande recon, plan, implementación y",
    "verificación, y el usuario aprueba la descomposición en la UI.",
    "Si el alcance actual es correcto, conserva el bloque",
    `\`\`\`${DECOMPOSITION_BLOCK} de la plantilla sin inventar ids ni herramientas.`,
    "No llames a herramientas que no existan: al aprobar, la app ejecuta",
    "`feature.propose_steps` y `feature.request_target` con esa propuesta.",
  );
  return lines.join("\n");
}

/** Esqueleto para que el coordinador (o el usuario) lo rellene. */
export function decompositionTemplate(feature: Feature): string {
  const lines = [`# Descomposición — ${feature.name}`, "", "## Targets y scopes"];

  if (feature.root) {
    lines.push(`- Metarepo ${feature.root.name} (\`${feature.root.relativePath}\`)`);
  }
  for (const target of feature.targets) {
    lines.push(
      `- ${target.name} (\`${target.relativePath}\`): ` +
        target.scopes.map((scope) => scope.path).join(", "),
    );
  }

  lines.push("", "## Brief por scope");
  for (const target of feature.targets) {
    for (const scope of target.scopes) {
      const where = scope.path === "." ? target.name : `${target.name} · ${scope.path}`;
      lines.push(`### ${where}`, "- Qué investigar:", "- Criterios de aceptación:", "");
    }
  }

  lines.push("## Orden y dependencias", "", "## Riesgos", "", "## Verificación", "");

  lines.push(
    "## Propuesta para la app",
    "",
    "```" + DECOMPOSITION_BLOCK,
    "{",
    '  "requestTargets": [],',
    '  "proposeSteps": [',
  );
  for (const [index, target] of feature.targets.entries()) {
    const comma = index < feature.targets.length - 1 ? "," : "";
    lines.push(
      `    { "targetId": "${target.id}", "scopes": ${JSON.stringify(
        target.scopes.map((scope) => scope.path),
      )} }${comma}`,
    );
  }
  lines.push("  ]", "}", "```", "");
  return lines.join("\n");
}
