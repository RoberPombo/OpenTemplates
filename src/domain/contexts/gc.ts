/** Presentación común de la recolección de contextos. */
import type { ContextGcCandidate } from "../../types";

export function totalBytes(candidates: ContextGcCandidate[]): number {
  return candidates.reduce((total, candidate) => total + candidate.sizeBytes, 0);
}

/** Tamaño legible con unidades binarias; sin decimales por debajo de 10. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "kB", "MB", "GB", "TB"];
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / 1024 ** exponent;
  const digits = exponent === 0 || value >= 10 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[exponent]}`;
}
