/**
 * Compositor del chat: borrador (texto, comando, skills adjuntas), envío con
 * cola/steer, edición de pendientes, parada y rebobinado. Mantiene la misma
 * lógica de envío que tenía `useChat`, separada de la composición.
 */
import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { CompositionRoot } from "../../CompositionRoot";
import { errorTextOr } from "../../domain/shared";
import {
  resolveCommandInvocation,
  type ChatCommand,
  type ChatSkill,
} from "../../domain/chat/commands";
import type { QueuedMessage } from "../../domain/chat/inbox";
import { replaceChatMessageId, type ChatMessage } from "../../domain/chat/messages";
import { splitRevertedMessages } from "../../domain/chat/revert";
import type { ChatStreamAction } from "../../domain/chat/stream";

type Input = {
  client: ChatServer;
  sessionId: string | null;
  commands: ChatCommand[];
  busy: boolean;
  revertMessageID: string | null;
  commitRevert: () => Promise<boolean>;
  stageRevert: (messageID: string) => Promise<boolean>;
  cancelInboxItem: (id: string) => Promise<boolean>;
  upsertInboxItem: (item: QueuedMessage) => void;
  pauseGoalIfActive: () => void;
  setMessages: Dispatch<SetStateAction<ChatMessage[]>>;
  dispatch: Dispatch<ChatStreamAction>;
  applySelection: (id: string) => Promise<void>;
  modelStorageKey: string;
  agentStorageKey: string;
  variantStorageKey: string;
  initialSessionId?: string | null;
  root: CompositionRoot;
};

export function useChatComposer({
  client,
  sessionId,
  commands,
  busy,
  revertMessageID,
  commitRevert,
  stageRevert,
  cancelInboxItem,
  upsertInboxItem,
  pauseGoalIfActive,
  setMessages,
  dispatch,
  applySelection,
  modelStorageKey,
  agentStorageKey,
  variantStorageKey,
  initialSessionId,
  root,
}: Input) {
  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const [command, setCommand] = useState<ChatCommand | null>(null);
  const [selectedSkills, setSelectedSkills] = useState<ChatSkill[]>([]);

  // Reinicio del compositor al cambiar de workspace o de ámbito: el comando y
  // las skills forman parte de un borrador de UI que no sobrevive al cambio.
  // oxlint-disable-next-line react/exhaustive-effect-dependencies -- reinicio deliberado al cambiar de ámbito
  useEffect(() => {
    // oxlint-disable-next-line react/set-state-in-effect -- reset deliberado por cambio de workspace/scope
    setCommand(null);
    setSelectedSkills([]);
  }, [
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- reinicio deliberado al cambiar de ámbito o sesión externa
    modelStorageKey,
    agentStorageKey,
    variantStorageKey,
    // `initialSessionId` no se lee en el efecto, pero identifica una sesión
    // abierta desde fuera (coordinador o carrera): su cambio debe reiniciar la
    // selección del compositor igual que un cambio de ámbito.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- reinicio intencional al abrir sesión externa
    initialSessionId,
    root,
  ]);

  const chooseCommand = useCallback((next: ChatCommand) => {
    setCommand(next);
  }, []);

  const clearCommand = useCallback(() => setCommand(null), []);

  const chooseSkill = useCallback((skill: ChatSkill) => {
    setSelectedSkills((prev) =>
      prev.some((item) => item.id === skill.id) ? prev : [...prev, skill],
    );
  }, []);

  const removeSkill = useCallback((id: string) => {
    setSelectedSkills((prev) => prev.filter((item) => item.id !== id));
  }, []);

  async function send() {
    const text = input.trim();
    const invocation = resolveCommandInvocation({ text, selected: command, commands });
    if ((!text && !invocation) || sending || !sessionId) return;
    const queueing = busy;
    setSending(true);
    if (revertMessageID) {
      // Enviar con un revert marcado lo confirma en el servidor: se adelanta el
      // commit para limpiar también la cola local antes del mensaje nuevo.
      const committed = await commitRevert();
      if (!committed) {
        setSending(false);
        return;
      }
      setMessages((prev) => splitRevertedMessages(prev, revertMessageID).visible);
    }
    dispatch({ kind: "error", error: null });
    const attachedSkills = selectedSkills.map((skill) => ({ id: skill.id }));
    const bubbleText = invocation
      ? `/${invocation.command.name}${invocation.args ? ` ${invocation.args}` : ""}`
      : text;
    setInput("");
    setCommand(null);
    setSelectedSkills([]);
    const localId = `local-${Date.now()}`;
    try {
      const id = sessionId;
      if (!queueing) {
        setMessages((prev) => [
          ...prev,
          {
            id: localId,
            role: "user",
            text: bubbleText,
            reasoning: "",
            tools: [],
            created: Date.now(),
          },
        ]);
        dispatch({ kind: "executionStarted" });
      }
      try {
        await applySelection(id);
      } catch (err) {
        dispatch({ kind: "error", error: errorTextOr(err) });
      }
      const delivery = queueing ? ("steer" as const) : undefined;
      if (invocation) {
        await client.session.command({
          sessionID: id,
          name: invocation.command.name,
          text: invocation.args,
          ...(attachedSkills.length > 0 ? { skills: attachedSkills } : {}),
          ...(delivery ? { delivery } : {}),
        });
      } else {
        const admitted = await client.session.prompt({
          sessionID: id,
          text,
          ...(attachedSkills.length > 0 ? { skills: attachedSkills } : {}),
          ...(delivery ? { delivery } : {}),
        });
        if (admitted) {
          if (queueing) {
            upsertInboxItem(admitted);
          } else {
            setMessages((prev) => replaceChatMessageId(prev, localId, admitted.id));
          }
        }
      }
    } catch (err) {
      dispatch({ kind: "error", error: errorTextOr(err) });
      if (queueing) {
        setInput(text);
      } else {
        dispatch({ kind: "busy", busy: false });
      }
    } finally {
      setSending(false);
    }
  }

  async function editInboxItem(item: QueuedMessage) {
    const cancelled = await cancelInboxItem(item.id);
    if (!cancelled) return;
    setInput((prev) => {
      const current = prev.trim();
      return current ? `${current}\n\n${item.text}` : item.text;
    });
  }

  async function stop() {
    if (!sessionId) return;
    pauseGoalIfActive();
    try {
      await client.session.interrupt({ sessionID: sessionId });
    } catch (err) {
      dispatch({ kind: "error", error: errorTextOr(err) });
    } finally {
      dispatch({ kind: "executionStopped" });
    }
  }

  async function rewindToMessage(message: ChatMessage) {
    if (!sessionId || message.role !== "user") return;
    const staged = await stageRevert(message.id);
    if (!staged) return;
    // El prompt original vuelve al composer (sin pisar lo que ya hubiera).
    setInput((prev) => {
      const current = prev.trim();
      return current ? `${current}\n\n${message.text}` : message.text;
    });
  }

  return {
    input,
    setInput,
    sending,
    command,
    selectedSkills,
    chooseCommand,
    clearCommand,
    chooseSkill,
    removeSkill,
    send,
    editInboxItem,
    stop,
    rewindToMessage,
  };
}
