import type { ContextGcCandidate, ContextGcOutcome } from "../../types";

/** Contextos de opencode sin uso, con vista previa y borrado confirmado. */
export interface ContextsGateway {
  candidates(): Promise<ContextGcCandidate[]>;
  delete(hashes: string[]): Promise<ContextGcOutcome>;
}
