/**
 * Handoff manual entre modelos/agentes: aplica la selección destino en la
 * sesión real, actualiza el estado/preferencias del chat y envía el prompt de
 * traspaso como mensaje de usuario (mismo patrón que el compositor).
 */
import { useCallback, useState, type Dispatch, type SetStateAction } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { Goal } from "../../domain/chat/goals";
import { buildHandoffPrompt } from "../../domain/chat/handoff";
import { replaceChatMessageId, type ChatMessage } from "../../domain/chat/messages";
import {
  agentLabel,
  effectiveVariant,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";
import type { ChatStreamAction } from "../../domain/chat/stream";
import { errorTextOr } from "../../domain/shared";

export type HandoffRequest = {
  modelKey: string;
  agentId: string;
  note: string;
};

type Input = {
  client: ChatServer;
  sessionId: string | null;
  models: ModelOption[];
  agents: AgentOption[];
  modelChoice: string;
  agentChoice: string;
  variant: string;
  goal: Goal | null;
  busy: boolean;
  revertMessageID: string | null;
  inboxCount: number;
  dispatch: Dispatch<ChatStreamAction>;
  setMessages: Dispatch<SetStateAction<ChatMessage[]>>;
};

export function useChatHandoff({
  client,
  sessionId,
  models,
  agents,
  modelChoice,
  agentChoice,
  variant,
  goal,
  busy,
  revertMessageID,
  inboxCount,
  dispatch,
  setMessages,
}: Input) {
  const [sending, setSending] = useState(false);

  const handoff = useCallback(
    async ({ modelKey, agentId, note }: HandoffRequest) => {
      if (!sessionId) throw new Error("No hay una sesión activa para hacer handoff.");
      if (busy || sending) throw new Error("Espera a que termine el turno actual.");
      if (revertMessageID) {
        throw new Error("Restaura la conversación rebobinada antes de hacer handoff.");
      }
      if (inboxCount > 0) {
        throw new Error("Resuelve los mensajes pendientes antes de hacer handoff.");
      }
      const targetModel = models.find((model) => model.key === modelKey);
      if (!targetModel) throw new Error("El modelo destino no está disponible.");
      const targetAgent = agents.find((agent) => agent.id === agentId)?.id ?? agentId;
      if (!targetAgent) throw new Error("El agente destino no está disponible.");
      const nextVariant = effectiveVariant(variant, targetModel);
      const prompt = buildHandoffPrompt({
        targetModel: targetModel.name,
        targetAgent: agentLabel(agents, targetAgent),
        goal: goal?.text,
        note,
      });
      const modelChanged = targetModel.key !== modelChoice;
      const agentChanged = targetAgent !== agentChoice;
      const localId = `local-${Date.now()}`;
      setSending(true);
      setMessages((prev) => [
        ...prev,
        {
          id: localId,
          role: "user",
          text: prompt,
          reasoning: "",
          tools: [],
          created: Date.now(),
        },
      ]);
      dispatch({ kind: "executionStarted" });
      try {
        if (modelChanged) {
          await client.session.switchModel({
            sessionID: sessionId,
            model: {
              id: targetModel.id,
              providerID: targetModel.providerID,
              ...(nextVariant ? { variant: nextVariant } : {}),
            },
          });
          dispatch({ kind: "modelChosen", key: targetModel.key, model: targetModel });
          dispatch({
            kind: "applied",
            model: `${sessionId}|${targetModel.key}|${nextVariant}`,
          });
        }
        if (agentChanged) {
          await client.session.switchAgent({ sessionID: sessionId, agent: targetAgent });
          dispatch({ kind: "choices", agentChoice: targetAgent });
          dispatch({ kind: "applied", agent: `${sessionId}|${targetAgent}` });
        }
        const admitted = await client.session.prompt({ sessionID: sessionId, text: prompt });
        if (admitted) {
          setMessages((prev) => replaceChatMessageId(prev, localId, admitted.id));
        }
      } catch (err) {
        setMessages((prev) => prev.filter((message) => message.id !== localId));
        dispatch({ kind: "busy", busy: false });
        throw new Error(errorTextOr(err), { cause: err });
      } finally {
        setSending(false);
      }
    },
    [
      agentChoice,
      agents,
      busy,
      client,
      dispatch,
      goal?.text,
      inboxCount,
      modelChoice,
      models,
      revertMessageID,
      sending,
      sessionId,
      setMessages,
      variant,
    ],
  );

  return { handoff };
}
