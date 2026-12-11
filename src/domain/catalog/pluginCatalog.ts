/**
 * Catálogo de plugins: fuentes JSON, entradas y utilidades puras.
 *
 * Un plugin de opencode se declara como package spec en `plugins` de la config
 * global (npm normal, scoped, con versión o un target git). Instalar es añadir
 * esa entrada a la config; opencode descarga el paquete al arrancar. Aquí solo
 * viven las reglas que no necesitan disco ni red.
 */
import { slugify } from "../shared/paths";

/** Id de la fuente integrada; su `url` es `null`. */
export const DEFAULT_PLUGIN_CATALOG_SOURCE_ID = "default";

export type PluginCatalogSource = {
  id: string;
  name: string;
  /** URL http(s) del JSON; `null` = listado empaquetado por defecto. */
  url: string | null;
  /** Segundos desde epoch. */
  addedAt: number;
};

export type PluginCatalogDraft = {
  name: string;
  url: string;
};

export type PluginCatalogEntry = {
  /** Id estable dentro de la fuente. */
  id: string;
  name: string;
  description: string;
  /** Package spec tal y como lo consume opencode (`opencode-notify`, `@scope/pkg@1.2.3`, `github:owner/repo`). */
  packageSpec: string;
  homepage: string | null;
  categories: string[];
  sourceId: string;
  installed: boolean;
};

/** Entrada tal y como viaja en el JSON de una fuente (sin estado local). */
export type PluginCatalogFileEntry = Omit<PluginCatalogEntry, "sourceId" | "installed">;

export type PluginCatalogParseResult =
  | { ok: true; entries: PluginCatalogFileEntry[] }
  | { ok: false; error: string };

export type PluginInstallPolicy = "skip" | "overwrite";

export type PluginInstallStatus = "installed" | "overwritten" | "skipped" | "error";

export type PluginInstallResult = {
  id: string;
  status: PluginInstallStatus;
  message?: string | null;
};

export type PluginCatalogInstallOutcome = {
  results: PluginInstallResult[];
  /** Aviso de la escritura, p. ej. copia de seguridad del JSONC. */
  notice: string | null;
};

const MAX_SOURCE_NAME = 120;
const MAX_ENTRY_ID = 80;
const MAX_DESCRIPTION = 600;
const MAX_CATEGORIES = 12;
const MAX_CATEGORY_LENGTH = 40;
const MAX_PACKAGE_SPEC = 300;
const MAX_ENTRIES = 200;
const ENTRY_ID_PATTERN = /^[A-Za-z0-9_-]+$/;

function hasControlChars(value: string): boolean {
  for (const char of value) {
    const code = char.charCodeAt(0);
    if (code < 32 || code === 127) return true;
  }
  return false;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Id de entrada seguro dentro del catálogo (no es el nombre del servidor). */
export function normalizePluginCatalogId(raw: string): string | null {
  const value = raw.trim();
  if (!value || value.length > MAX_ENTRY_ID || !ENTRY_ID_PATTERN.test(value)) return null;
  return value;
}

/**
 * Un package spec no puede empezar por «-», llevar espacios/control ni pasar
 * de 300 caracteres. Se aceptan npm, scoped, versión y targets git.
 */
export function normalizePluginPackageSpec(raw: string): string | null {
  const value = raw.trim();
  if (!value || value.length > MAX_PACKAGE_SPEC) return null;
  if (value.startsWith("-") || /\s/.test(value) || hasControlChars(value)) return null;
  if (!/[A-Za-z0-9@]/.test(value)) return null;
  return value;
}

/** URL de fuente http(s) normalizada; `null` si no es válida. */
export function normalizePluginCatalogSourceUrl(raw: string): string | null {
  const value = raw.trim();
  if (!value || value.startsWith("-") || /\s/.test(value) || hasControlChars(value)) return null;
  let parsed: URL;
  try {
    parsed = new URL(value);
  } catch {
    return null;
  }
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") return null;
  if (!parsed.hostname) return null;
  return parsed.toString();
}

function validateEntry(raw: unknown): PluginCatalogFileEntry | string {
  if (!isRecord(raw)) return "Cada plugin del catálogo debe ser un objeto.";
  const id = normalizePluginCatalogId(typeof raw.id === "string" ? raw.id : "");
  if (!id) return "Cada plugin necesita un id con letras, números, «_» o «-».";
  const name = typeof raw.name === "string" ? raw.name.trim() : "";
  if (!name) return `El plugin «${id}» necesita un nombre.`;
  if (name.length > MAX_SOURCE_NAME) {
    return `El nombre de «${id}» no puede pasar de ${MAX_SOURCE_NAME} caracteres.`;
  }
  const packageSpec = normalizePluginPackageSpec(
    typeof raw.package === "string" ? raw.package : "",
  );
  if (!packageSpec) return `El plugin «${id}» necesita un package spec válido.`;
  const description =
    typeof raw.description === "string" ? raw.description.trim().slice(0, MAX_DESCRIPTION) : "";
  const homepage =
    typeof raw.homepage === "string" && raw.homepage.trim()
      ? normalizePluginCatalogSourceUrl(raw.homepage)
      : null;
  if (typeof raw.homepage === "string" && raw.homepage.trim() && !homepage) {
    return `La página de «${id}» debe ser una URL http(s).`;
  }
  const categories: string[] = [];
  if (raw.categories != null) {
    if (!Array.isArray(raw.categories)) {
      return `Las categorías de «${id}» deben ser una lista.`;
    }
    for (const value of raw.categories) {
      const category = typeof value === "string" ? value.trim() : "";
      if (!category || category.length > MAX_CATEGORY_LENGTH) {
        return `Las categorías de «${id}» deben ser textos de hasta ${MAX_CATEGORY_LENGTH} caracteres.`;
      }
      if (!categories.includes(category)) categories.push(category);
    }
    if (categories.length > MAX_CATEGORIES) {
      return `«${id}» pasa de ${MAX_CATEGORIES} categorías.`;
    }
  }
  return {
    id,
    name,
    description,
    packageSpec,
    homepage,
    categories,
  };
}

/** Valida el JSON de una fuente: `{ version: 1, plugins: [...] }`. */
export function parsePluginCatalogFile(raw: unknown): PluginCatalogParseResult {
  if (!isRecord(raw)) return { ok: false, error: "El catálogo debe ser un objeto JSON." };
  if (raw.version !== 1) {
    return { ok: false, error: "El catálogo debe declarar version: 1." };
  }
  if (!Array.isArray(raw.plugins)) {
    return { ok: false, error: "El catálogo debe tener una lista «plugins»." };
  }
  if (raw.plugins.length > MAX_ENTRIES) {
    return { ok: false, error: `El catálogo admite como máximo ${MAX_ENTRIES} plugins.` };
  }
  const entries: PluginCatalogFileEntry[] = [];
  const ids = new Set<string>();
  const packages = new Set<string>();
  for (const item of raw.plugins) {
    const parsed = validateEntry(item);
    if (typeof parsed === "string") return { ok: false, error: parsed };
    if (ids.has(parsed.id)) {
      return { ok: false, error: `Hay dos plugins con el id «${parsed.id}».` };
    }
    if (packages.has(parsed.packageSpec)) {
      return { ok: false, error: `El package «${parsed.packageSpec}» está repetido.` };
    }
    ids.add(parsed.id);
    packages.add(parsed.packageSpec);
    entries.push(parsed);
  }
  return { ok: true, entries };
}

export function uniquePluginCatalogSourceId(url: string, existingIds: Iterable<string>): string {
  const base = slugify(url.replace(/^https?:\/\//i, "")) || "fuente";
  const used = new Set(existingIds);
  let candidate = base;
  let suffix = 2;
  while (used.has(candidate)) {
    candidate = `${base}-${suffix}`;
    suffix += 1;
  }
  return candidate;
}

export function buildPluginCatalogSource(
  draft: PluginCatalogDraft,
  existing: PluginCatalogSource[],
  nowSeconds = Math.floor(Date.now() / 1000),
): PluginCatalogSource {
  const url = normalizePluginCatalogSourceUrl(draft.url);
  if (!url) {
    throw new Error("La fuente debe ser una URL http(s) válida con un JSON de catálogo.");
  }
  const duplicate = existing.find((source) => source.url?.toLowerCase() === url.toLowerCase());
  if (duplicate) {
    throw new Error(`Esa URL ya está en el catálogo como «${duplicate.name}».`);
  }
  const fallback = new URL(url).hostname;
  const name = (draft.name.trim() || fallback).slice(0, MAX_SOURCE_NAME);
  if (!name) throw new Error("La fuente necesita un nombre.");
  return {
    id: uniquePluginCatalogSourceId(
      url,
      existing.map((source) => source.id),
    ),
    name,
    url,
    addedAt: nowSeconds,
  };
}

export function searchPluginCatalogEntries(
  entries: PluginCatalogEntry[],
  query: string,
): PluginCatalogEntry[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return entries;
  return entries.filter((entry) =>
    `${entry.id} ${entry.name} ${entry.description} ${entry.categories.join(" ")} ${entry.packageSpec}`
      .toLowerCase()
      .includes(needle),
  );
}

export function installedPluginCatalogIds(entries: PluginCatalogEntry[]): Set<string> {
  return new Set(entries.filter((entry) => entry.installed).map((entry) => entry.id));
}

/** Etiqueta corta para el resultado de una instalación. */
export function pluginCatalogInstallLabel(result: PluginInstallResult): string {
  switch (result.status) {
    case "installed":
      return "instalado";
    case "overwritten":
      return "sobrescrito";
    case "skipped":
      return "omitido";
    default:
      return "error";
  }
}
