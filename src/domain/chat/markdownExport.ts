/**
 * Exportación legible de una sesión a Markdown. Lógica pura: no conoce React,
 * HTTP ni Tauri. Recibe la transferencia que devuelve `session.export` (ya
 * saneada si el usuario pidió sanear) y pinta título, mensajes de usuario y
 * agente, razonamiento y llamadas a herramientas con su estado.
 *
 * Los mensajes de sistema, compactaciones y cambios de modelo/agente quedan
 * fuera: no forman parte de la conversación que se quiere leer o compartir.
 */
import type { SessionTransfer, SessionTransferMessage } from "./transfer";

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function text(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

/** Colapsa saltos y espacios para títulos y líneas de una sola tirada. */
function singleLine(value: string): string {
  return value.replace(/\s+/g, " ").trim();
}

/** Código inline con suficiente número de backticks como para no romperse. */
function inlineCode(value: string): string {
  const clean = singleLine(value) || "?";
  let longest = 0;
  for (const match of clean.matchAll(/`+/g)) longest = Math.max(longest, match[0].length);
  const delimiter = "`".repeat(longest + 1);
  const pad = clean.startsWith("`") || clean.endsWith("`") ? " " : "";
  return `${delimiter}${pad}${clean}${pad}${delimiter}`;
}

/** Cita en bloque: cada línea lleva `>` para conservar los saltos. */
function blockquote(value: string): string {
  return value
    .split("\n")
    .map((line) => (line.length > 0 ? `> ${line}` : ">"))
    .join("\n");
}

function toolDetail(state: Record<string, unknown> | null): string {
  const input = record(state?.input) ?? {};
  const candidate =
    input.command ??
    input.description ??
    input.filePath ??
    input.path ??
    input.pattern ??
    input.query ??
    input.url ??
    "";
  return typeof candidate === "string" ? singleLine(candidate).slice(0, 160) : "";
}

function attachmentNames(message: SessionTransferMessage): string[] {
  return list(message.files).flatMap((item) => {
    const name = text(record(item)?.name)?.trim();
    return name ? [name] : [];
  });
}

function userSection(message: SessionTransferMessage): string[] {
  const body = text(message.text)?.trim() ?? "";
  const files = attachmentNames(message);
  if (!body && files.length === 0) return [];
  const section = ["## Usuario"];
  if (body) section.push(body);
  if (files.length > 0) section.push(`_Adjuntos: ${files.map(inlineCode).join(", ")}_`);
  return section;
}

function toolSection(part: Record<string, unknown>): string {
  const state = record(part.state);
  const name = text(part.name) ?? "tool";
  const status = text(state?.status) ?? "unknown";
  const detail = toolDetail(state);
  const heading = `### Herramienta: ${inlineCode(name)} (${status})`;
  return detail ? `${heading}\n\nDetalle: ${inlineCode(detail)}` : heading;
}

function assistantSection(message: SessionTransferMessage): string[] {
  const sections: string[] = [];
  for (const raw of list(message.content)) {
    const part = record(raw);
    if (!part) continue;
    const type = text(part.type);
    if (type === "text") {
      const body = text(part.text)?.trim() ?? "";
      if (body) sections.push(body);
    } else if (type === "reasoning") {
      const value = text(part.text)?.trim() ?? "";
      if (value) sections.push(`### Razonamiento\n\n${blockquote(value)}`);
    } else if (type === "tool") {
      sections.push(toolSection(part));
    }
  }
  if (sections.length === 0) return [];
  return ["## Agente", ...sections];
}

/** Convierte una transferencia de sesión en un documento Markdown legible. */
export function sessionToMarkdown(transfer: SessionTransfer): string {
  const title = singleLine(text(transfer.info?.title) ?? "") || "Sesión";
  const blocks: string[] = [`# ${title}`];
  for (const message of transfer.messages) {
    if (message.type === "user") blocks.push(...userSection(message));
    else if (message.type === "assistant") blocks.push(...assistantSection(message));
  }
  return `${blocks.join("\n\n")}\n`;
}
