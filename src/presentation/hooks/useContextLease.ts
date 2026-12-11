/**
 * Lease de actividad de un contexto. Mientras está activo avisa a Rust y lo
 * renueva periódicamente; al desmontar o cambiar la condición lo libera.
 */
import { useEffect } from "react";
import { useOptionalAppContext } from "../context/AppContext";

const RENEW_MS = 60_000;

export function useContextLease(
  contextHash: string | null | undefined,
  leaseId: string,
  reason: string,
  active: boolean,
) {
  const root = useOptionalAppContext();

  useEffect(() => {
    if (!root || !active || !contextHash) return;
    let alive = true;
    const send = (next: boolean) => {
      void root.contexts
        .lease({ contextHash, leaseId, reason, active: next })
        .catch(() => undefined);
    };
    send(true);
    const timer = window.setInterval(() => {
      if (alive) send(true);
    }, RENEW_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
      send(false);
    };
  }, [active, contextHash, leaseId, reason, root]);
}
