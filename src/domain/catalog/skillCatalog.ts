/**
 * Catálogo de skills: fuentes Git, resultados de escaneo y utilidades puras.
 *
 * Las fuentes se persisten en Rust (app data) y los repositorios se clonan en
 * superficial para leer `SKILL.md`; aquí solo viven las reglas que no necesitan
 * tocar disco ni red. La ruta de instalación es la biblioteca global de
 * opencode: `~/.config/opencode/skills/<id>`.
 */
import { slugify } from "../shared/paths";

export type SkillCatalogSource = {
  id: string;
  name: string;
  /** `owner/repo` o una URL git (https o git@). */
  repo: string;
  /** Subcarpeta del repo donde buscar skills; `null` = raíz. */
  subpath: string | null;
  /** Segundos desde epoch. */
  addedAt: number;
};

export type SkillCatalogDraft = {
  name: string;
  repo: string;
  subpath: string;
};

export type CatalogSkill = {
  id: string;
  name: string;
  description: string;
  /** Ruta relativa dentro del repo; se usa para copiar la carpeta. */
  subpath: string;
  sourceId: string;
  repo: string;
  installed: boolean;
};

export type CatalogInstallPolicy = "skip" | "overwrite";

export type CatalogInstallStatus = "installed" | "overwritten" | "skipped" | "error";

export type CatalogInstallResult = {
  id: string;
  status: CatalogInstallStatus;
  path?: string | null;
  message?: string | null;
};

const MAX_NAME_LENGTH = 120;

function hasControlChars(value: string): boolean {
  for (const char of value) {
    const code = char.charCodeAt(0);
    if (code < 32 || code === 127) return true;
  }
  return false;
}

/** Acepta `owner/repo`, `https://…` y `git@host:owner/repo`. */
export function normalizeCatalogRepo(raw: string): string | null {
  let value = raw.trim().replace(/\/+$/, "");
  if (!value || value.startsWith("-") || /\s/.test(value) || hasControlChars(value)) return null;
  if (value.includes("..")) return null;
  value = value.replace(/\.git$/, "").replace(/\/+$/, "");
  if (!value) return null;
  if (/^(https?:\/\/|git@)/.test(value)) {
    return value;
  }
  if (!/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(value)) return null;
  return value;
}

export type CatalogSubpathResult =
  | { ok: true; value: string | null }
  | { ok: false; error: string };

export function normalizeCatalogSubpath(raw: string | null | undefined): CatalogSubpathResult {
  const value = (raw ?? "").trim();
  if (!value) return { ok: true, value: null };
  if (value.startsWith("/") || value.endsWith("/") || value.includes("\\")) {
    return { ok: false, error: "La subcarpeta debe ser relativa, sin «/» inicial ni final." };
  }
  if (hasControlChars(value)) {
    return { ok: false, error: "La subcarpeta no puede llevar caracteres de control." };
  }
  const parts = value.split("/");
  if (parts.some((part) => !part || part === "." || part === "..")) {
    return { ok: false, error: "La subcarpeta debe ser relativa y no puede contener «..»." };
  }
  return { ok: true, value };
}

/** Id estable y único dentro del catálogo; sirve también como carpeta destino. */
export function uniqueCatalogSourceId(
  repo: string,
  subpath: string | null,
  existingIds: Iterable<string>,
): string {
  const base = [slugify(repo) || "fuente", subpath ? slugify(subpath) : ""]
    .filter(Boolean)
    .join("-");
  const used = new Set(existingIds);
  let candidate = base;
  let suffix = 2;
  while (used.has(candidate)) {
    candidate = `${base}-${suffix}`;
    suffix += 1;
  }
  return candidate;
}

export function buildCatalogSource(
  draft: SkillCatalogDraft,
  existing: SkillCatalogSource[],
  nowSeconds = Math.floor(Date.now() / 1000),
): SkillCatalogSource {
  const repo = normalizeCatalogRepo(draft.repo);
  if (!repo) {
    throw new Error("El repositorio debe ser owner/repo o una URL git válida.");
  }
  const subpath = normalizeCatalogSubpath(draft.subpath);
  if (!subpath.ok) throw new Error(subpath.error);
  const duplicate = existing.find(
    (source) =>
      source.repo.toLowerCase() === repo.toLowerCase() &&
      (source.subpath ?? null) === subpath.value,
  );
  if (duplicate) {
    throw new Error(`Ese repositorio ya está en el catálogo como «${duplicate.name}».`);
  }
  const name = draft.name.trim() || repo.split("/").pop() || repo;
  if (name.length > MAX_NAME_LENGTH) {
    throw new Error(`El nombre no puede pasar de ${MAX_NAME_LENGTH} caracteres.`);
  }
  return {
    id: uniqueCatalogSourceId(
      repo,
      subpath.value,
      existing.map((source) => source.id),
    ),
    name,
    repo,
    subpath: subpath.value,
    addedAt: nowSeconds,
  };
}

export function searchCatalogSkills(skills: CatalogSkill[], query: string): CatalogSkill[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return skills;
  return skills.filter((skill) =>
    `${skill.id} ${skill.name} ${skill.description} ${skill.repo} ${skill.subpath}`
      .toLowerCase()
      .includes(needle),
  );
}

export function installedCatalogSkillIds(skills: CatalogSkill[]): Set<string> {
  return new Set(skills.filter((skill) => skill.installed).map((skill) => skill.id));
}

/** Enlace navegable a GitHub cuando el repo es de GitHub; `null` si no se puede. */
export function catalogGithubUrl(repo: string, subpath?: string | null): string | null {
  let base: string;
  const ssh = repo.match(/^git@github\.com:(.+)$/i);
  if (ssh) {
    base = `https://github.com/${ssh[1]}`;
  } else if (/^https?:\/\/github\.com\//i.test(repo)) {
    base = repo.replace(/\/+$/, "");
  } else if (/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repo)) {
    base = `https://github.com/${repo}`;
  } else {
    return null;
  }
  const path = (subpath ?? "")
    .split("/")
    .filter(Boolean)
    .map((part) => encodeURIComponent(part))
    .join("/");
  return path ? `${base}/tree/HEAD/${path}` : base;
}

/** Etiqueta corta para el resultado de una instalación. */
export function catalogInstallLabel(result: CatalogInstallResult): string {
  switch (result.status) {
    case "installed":
      return "instalada";
    case "overwritten":
      return "sobrescrita";
    case "skipped":
      return "omitida";
    default:
      return "error";
  }
}
