import type { ContextGcCandidate, ContextGcOutcome, ContextRuntimeInfo } from "../../types";

/** Contextos de opencode sin uso, con vista previa y borrado confirmado. */
export interface ContextsGateway {
  candidates(): Promise<ContextGcCandidate[]>;
  delete(hashes: string[]): Promise<ContextGcOutcome>;
  /** Estado de todas las huellas, incluidas las suspendidas. */
  runtime(): Promise<ContextRuntimeInfo[]>;
  /** Alta, renovación o baja de un lease de actividad de la UI. */
  lease(input: {
    contextHash: string;
    leaseId: string;
    reason: string;
    active: boolean;
  }): Promise<void>;
}
