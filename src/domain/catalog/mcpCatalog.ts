/**
 * Catálogo de MCPs: fuentes JSON, entradas y utilidades puras.
 *
 * La fuente por defecto viene empaquetada en Rust; las fuentes añadidas son
 * URLs que devuelven `{ version: 1, mcps: [...] }`. Instalar un MCP es fusionar
 * su servidor en la configuración global de opencode (`mcp`), no copiar un
 * árbol de ficheros. Aquí solo viven las reglas que no necesitan disco ni red.
 */
import { slugify } from "../shared/paths";

/** Id de la fuente integrada; su `url` es `null`. */
export const DEFAULT_MCP_CATALOG_SOURCE_ID = "default";

export type McpCatalogSource = {
  id: string;
  name: string;
  /** URL http(s) del JSON; `null` = listado empaquetado por defecto. */
  url: string | null;
  /** Segundos desde epoch. */
  addedAt: number;
};

export type McpCatalogDraft = {
  name: string;
  url: string;
};

export type McpCatalogAuth =
  | { type: "none" }
  | {
      type: "token";
      header: string;
      prefix?: string | null;
      optional?: boolean;
      helpUrl?: string | null;
    };

export type McpCatalogConfig = Record<string, unknown>;

export type McpCatalogEntry = {
  /** Nombre del servidor en la config de opencode; único. */
  id: string;
  name: string;
  description: string;
  homepage: string | null;
  categories: string[];
  auth: McpCatalogAuth;
  /** Config final del servidor: `{ type: "remote" | "local", ... }`. */
  config: McpCatalogConfig;
  sourceId: string;
  installed: boolean;
};

/** Entrada tal y como viaja en el JSON de una fuente (sin estado local). */
export type McpCatalogFileEntry = Omit<McpCatalogEntry, "sourceId" | "installed">;

export type McpCatalogParseResult =
  | { ok: true; entries: McpCatalogFileEntry[] }
  | { ok: false; error: string };

export type McpInstallPolicy = "skip" | "overwrite";

export type McpInstallStatus = "installed" | "overwritten" | "skipped" | "error";

export type McpInstallResult = {
  id: string;
  status: McpInstallStatus;
  message?: string | null;
};

export type McpCatalogInstallOutcome = {
  results: McpInstallResult[];
  /** Aviso de la escritura, p. ej. copia de seguridad del JSONC. */
  notice: string | null;
};

const MAX_SOURCE_NAME = 120;
const MAX_SERVER_NAME = 64;
const MAX_DESCRIPTION = 600;
const MAX_CATEGORIES = 12;
const MAX_CATEGORY_LENGTH = 40;
const MAX_ENTRIES = 200;
const MAX_COMMAND_PARTS = 64;
const SERVER_NAME_PATTERN = /^[A-Za-z0-9_-]+$/;
const HEADER_PATTERN = /^[A-Za-z0-9-]+$/;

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

function cloneConfig(config: McpCatalogConfig): McpCatalogConfig {
  const cloned: McpCatalogConfig = { ...config };
  if (isRecord(config.headers)) cloned.headers = { ...config.headers };
  return cloned;
}

/** Nombre de servidor seguro para opencode y para la config fusionada. */
export function normalizeMcpServerName(raw: string): string | null {
  const value = raw.trim();
  if (!value || value.length > MAX_SERVER_NAME) return null;
  if (value.includes("..") || !SERVER_NAME_PATTERN.test(value)) return null;
  return value;
}

/** URL de fuente http(s) normalizada; `null` si no es válida. */
export function normalizeMcpCatalogSourceUrl(raw: string): string | null {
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

export type McpConfigValidation = { ok: true } | { ok: false; error: string };

/** La config debe ser un servidor remoto con URL http(s) o local con comando. */
export function validateMcpCatalogConfig(config: unknown): McpConfigValidation {
  if (!isRecord(config)) {
    return { ok: false, error: "La config del MCP debe ser un objeto." };
  }
  const type = config.type;
  if (type === "remote") {
    const url = typeof config.url === "string" ? config.url.trim() : "";
    if (!url) return { ok: false, error: "Un MCP remoto necesita «url»." };
    let parsed: URL;
    try {
      parsed = new URL(url);
    } catch {
      return { ok: false, error: `La URL del MCP no es válida: «${url}».` };
    }
    if (parsed.protocol !== "https:" && parsed.protocol !== "http:") {
      return { ok: false, error: "La URL del MCP debe ser http(s)." };
    }
    return { ok: true };
  }
  if (type === "local") {
    const command = config.command;
    if (!Array.isArray(command) || command.length === 0) {
      return { ok: false, error: "Un MCP local necesita un «command» no vacío." };
    }
    if (command.length > MAX_COMMAND_PARTS) {
      return { ok: false, error: `El comando pasa de ${MAX_COMMAND_PARTS} partes.` };
    }
    if (command.some((part) => typeof part !== "string" || !part.trim())) {
      return { ok: false, error: "Cada parte del comando debe ser texto no vacío." };
    }
    return { ok: true };
  }
  return { ok: false, error: "La config debe tener type «remote» o «local»." };
}

function validateAuth(raw: unknown): McpCatalogAuth | null {
  if (!isRecord(raw)) return { type: "none" };
  if (raw.type === "none") return { type: "none" };
  if (raw.type !== "token") return null;
  const header = typeof raw.header === "string" ? raw.header.trim() : "";
  if (!header || !HEADER_PATTERN.test(header)) return null;
  const prefix = raw.prefix == null ? null : String(raw.prefix);
  const helpUrl = typeof raw.helpUrl === "string" ? raw.helpUrl.trim() : "";
  return {
    type: "token",
    header,
    prefix,
    optional: raw.optional === true,
    helpUrl: helpUrl || null,
  };
}

function validateEntry(raw: unknown): McpCatalogFileEntry | string {
  if (!isRecord(raw)) return "Cada MCP del catálogo debe ser un objeto.";
  const id = normalizeMcpServerName(typeof raw.id === "string" ? raw.id : "");
  if (!id) {
    return "Cada MCP necesita un id de servidor con letras, números, «_» o «-».";
  }
  const name = typeof raw.name === "string" ? raw.name.trim() : "";
  if (!name) return `El MCP «${id}» necesita un nombre.`;
  if (name.length > MAX_SOURCE_NAME) {
    return `El nombre de «${id}» no puede pasar de ${MAX_SOURCE_NAME} caracteres.`;
  }
  const description =
    typeof raw.description === "string" ? raw.description.trim().slice(0, MAX_DESCRIPTION) : "";
  const homepage =
    typeof raw.homepage === "string" && raw.homepage.trim()
      ? normalizeMcpCatalogSourceUrl(raw.homepage)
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
  const auth = validateAuth(raw.auth);
  if (!auth) {
    return `La auth de «${id}» debe ser «none» o un token con header válido.`;
  }
  const config = isRecord(raw.config) ? raw.config : null;
  if (!config) return `El MCP «${id}» necesita config.`;
  const configCheck = validateMcpCatalogConfig(config);
  if (!configCheck.ok) return `«${id}»: ${configCheck.error}`;
  return {
    id,
    name,
    description,
    homepage,
    categories,
    auth,
    config: cloneConfig(config),
  };
}

/** Valida el JSON de una fuente: `{ version: 1, mcps: [...] }`. */
export function parseMcpCatalogFile(raw: unknown): McpCatalogParseResult {
  if (!isRecord(raw)) return { ok: false, error: "El catálogo debe ser un objeto JSON." };
  if (raw.version !== 1) {
    return { ok: false, error: "El catálogo debe declarar version: 1." };
  }
  if (!Array.isArray(raw.mcps)) {
    return { ok: false, error: "El catálogo debe tener una lista «mcps»." };
  }
  if (raw.mcps.length > MAX_ENTRIES) {
    return { ok: false, error: `El catálogo admite como máximo ${MAX_ENTRIES} MCPs.` };
  }
  const entries: McpCatalogFileEntry[] = [];
  const seen = new Set<string>();
  for (const item of raw.mcps) {
    const parsed = validateEntry(item);
    if (typeof parsed === "string") return { ok: false, error: parsed };
    if (seen.has(parsed.id)) {
      return { ok: false, error: `Hay dos MCPs con el id «${parsed.id}».` };
    }
    seen.add(parsed.id);
    entries.push(parsed);
  }
  return { ok: true, entries };
}

/** Id estable de una fuente añadida, único dentro del catálogo. */
export function uniqueMcpCatalogSourceId(url: string, existingIds: Iterable<string>): string {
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

export function buildMcpCatalogSource(
  draft: McpCatalogDraft,
  existing: McpCatalogSource[],
  nowSeconds = Math.floor(Date.now() / 1000),
): McpCatalogSource {
  const url = normalizeMcpCatalogSourceUrl(draft.url);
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
    id: uniqueMcpCatalogSourceId(
      url,
      existing.map((source) => source.id),
    ),
    name,
    url,
    addedAt: nowSeconds,
  };
}

export function searchMcpCatalogEntries(
  entries: McpCatalogEntry[],
  query: string,
): McpCatalogEntry[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return entries;
  return entries.filter((entry) =>
    `${entry.id} ${entry.name} ${entry.description} ${entry.categories.join(" ")} ${mcpCatalogEntryEndpoint(entry)}`
      .toLowerCase()
      .includes(needle),
  );
}

export function installedMcpCatalogIds(entries: McpCatalogEntry[]): Set<string> {
  return new Set(entries.filter((entry) => entry.installed).map((entry) => entry.id));
}

/** URL remota o comando local, para mostrar en la lista y buscar. */
export function mcpCatalogEntryEndpoint(entry: McpCatalogEntry): string {
  const config = entry.config;
  if (typeof config.url === "string") return config.url;
  if (Array.isArray(config.command)) {
    return config.command.filter((part): part is string => typeof part === "string").join(" ");
  }
  return "";
}

export function mcpCatalogAuthLabel(auth: McpCatalogAuth): string {
  if (auth.type === "none") return "sin auth";
  return `token · ${auth.header}`;
}

/** Token obligatorio que falta para instalar la entrada. */
export function missingMcpCatalogToken(entry: McpCatalogEntry, token: string | undefined): boolean {
  if (entry.auth.type !== "token" || entry.auth.optional) return false;
  return !(token ?? "").trim();
}

/**
 * Copia la config de la entrada y, si hay token, lo añade al header indicado:
 * `headers[header] = prefix + token`. No muta la entrada.
 */
export function applyMcpCatalogToken(
  entry: McpCatalogEntry,
  token: string | undefined,
): McpCatalogConfig {
  const config = cloneConfig(entry.config);
  if (entry.auth.type !== "token") return config;
  const value = (token ?? "").trim();
  if (!value) return config;
  const headers = isRecord(config.headers) ? { ...config.headers } : {};
  headers[entry.auth.header] = `${entry.auth.prefix ?? ""}${value}`;
  config.headers = headers;
  return config;
}

/** Etiqueta corta para el resultado de una instalación. */
export function mcpCatalogInstallLabel(result: McpInstallResult): string {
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
