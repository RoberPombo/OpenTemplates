/**
 * Rebobinado de conversación (`session.revert.*` de opencode 2.6).
 *
 * Carga el corte que el servidor tuviera ya marcado al abrir la sesión, expone
 * stage/clear/commit con `files: false` para no tocar el checkout y ofrece
 * setters estrechos para que el bucle SSE mantenga el estado al día.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { errorTextOr } from "../../domain/shared";

export type UseChatRevertInput = {
  client: ChatServer;
  sessionId: string | null;
};

export function useChatRevert({ client, sessionId }: UseChatRevertInput) {
  const [revertMessageID, setRevertMessageID] = useState<string | null>(null);
  const [revertBusy, setRevertBusy] = useState(false);
  const [revertError, setRevertError] = useState<string | null>(null);
  /** Si un evento ya fijó el estado, no lo pisa la lectura inicial de `session.get`. */
  const touchedRef = useRef(false);

  useEffect(() => {
    let alive = true;
    touchedRef.current = false;
    // oxlint-disable-next-line react/set-state-in-effect -- reset y carga al cambiar de sesión
    setRevertMessageID(null);
    setRevertBusy(false);
    setRevertError(null);
    if (!sessionId) return;
    void (async () => {
      try {
        const info = await client.session.get({ sessionID: sessionId });
        if (alive && !touchedRef.current) setRevertMessageID(info?.revertMessageID ?? null);
      } catch {
        // Servidor antiguo o sesión ilegible: se sigue sin corte marcado.
      }
    })();
    return () => {
      alive = false;
    };
  }, [client, sessionId]);

  const markStaged = useCallback((messageID: string) => {
    touchedRef.current = true;
    setRevertMessageID(messageID);
    setRevertError(null);
  }, []);

  const markCleared = useCallback(() => {
    touchedRef.current = true;
    setRevertMessageID(null);
  }, []);

  const stageRevert = useCallback(
    async (messageID: string): Promise<boolean> => {
      if (!sessionId) return false;
      setRevertBusy(true);
      try {
        const info = await client.session.revert.stage({
          sessionID: sessionId,
          messageID,
          files: false,
        });
        touchedRef.current = true;
        setRevertMessageID(info?.messageID ?? messageID);
        setRevertError(null);
        return true;
      } catch (err) {
        setRevertError(errorTextOr(err));
        return false;
      } finally {
        setRevertBusy(false);
      }
    },
    [client, sessionId],
  );

  const clearRevert = useCallback(async (): Promise<boolean> => {
    if (!sessionId) return false;
    setRevertBusy(true);
    try {
      await client.session.revert.clear({ sessionID: sessionId });
      touchedRef.current = true;
      setRevertMessageID(null);
      setRevertError(null);
      return true;
    } catch (err) {
      setRevertError(errorTextOr(err));
      return false;
    } finally {
      setRevertBusy(false);
    }
  }, [client, sessionId]);

  const commitRevert = useCallback(async (): Promise<boolean> => {
    if (!sessionId) return false;
    setRevertBusy(true);
    try {
      await client.session.revert.commit({ sessionID: sessionId });
      touchedRef.current = true;
      setRevertMessageID(null);
      setRevertError(null);
      return true;
    } catch (err) {
      setRevertError(errorTextOr(err));
      return false;
    } finally {
      setRevertBusy(false);
    }
  }, [client, sessionId]);

  return {
    revertMessageID,
    revertBusy,
    revertError,
    stageRevert,
    clearRevert,
    commitRevert,
    markStaged,
    markCleared,
  };
}
