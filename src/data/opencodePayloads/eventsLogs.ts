/**
 * Estrechado de eventos del servidor, líneas de log y resultado de decisiones
 * del objetivo de sesión (`toServerEvent`, `session.log`, `generate.decisions`).
 */
import {
  GOAL_DECISION_NAME,
  GOAL_VERDICTS,
  type GoalDecisionResult,
  type GoalVerdict,
} from "../../domain/chat/goals";
import { isInboxDelivery } from "../../domain/chat/inbox";
import { sessionLogLevel, type SessionLogLine, type SessionLogLevel } from "../../domain/chat/logs";
import type { ChatServerEvent } from "../../domain/repositories/ChatGateway";
import { count, list, record, text } from "./shared";
import { toSessionAsset, toQueuedMessage } from "./messagesAssets";
import {
  toAgentForm,
  toFormSettled,
  toPermissionReply,
  toPermissionRequest,
} from "./permissionsForms";

/**
 * Estrecha los eventos que la presentación consume tipados. El resto se deja
 * intacto: el reducer de streaming sigue leyendo `data` como `unknown`.
 */
export function toServerEvent(event: { type: string; data?: unknown }): ChatServerEvent {
  switch (event.type) {
    case "permission.asked": {
      const permission = toPermissionRequest(event.data);
      return permission ? { ...event, permission } : event;
    }
    case "permission.replied": {
      const permissionReply = toPermissionReply(event.data);
      return permissionReply ? { ...event, permissionReply } : event;
    }
    case "form.created": {
      const form = toAgentForm(record(event.data)?.form ?? event.data);
      return form ? { ...event, form } : event;
    }
    case "form.replied":
    case "form.cancelled": {
      const formSettled = toFormSettled(event.data);
      return formSettled ? { ...event, formSettled } : event;
    }
    case "mcp.status.changed": {
      const server = text(record(event.data)?.server);
      return server ? { ...event, mcp: { server } } : event;
    }
    case "session.asset.added":
    case "session.asset.updated": {
      const asset = toSessionAsset(record(event.data)?.asset);
      if (!asset) return event;
      return {
        ...event,
        sessionAsset: {
          action: event.type === "session.asset.added" ? "added" : "updated",
          asset,
        },
      };
    }
    case "session.asset.removed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const assetID = text(data?.assetID);
      if (!sessionID || !assetID) return event;
      return { ...event, sessionAssetRemoved: { sessionID, assetID } };
    }
    case "session.inbox.enqueued": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      const item = toQueuedMessage(data?.item, { id: inboxID });
      if (!sessionID || !inboxID || !item) return event;
      return { ...event, inboxEnqueued: { sessionID, item } };
    }
    case "session.inbox.delivered":
    case "session.inbox.cancelled": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      if (!sessionID || !inboxID) return event;
      return { ...event, inboxRemoved: { sessionID, id: inboxID } };
    }
    case "session.inbox.delivery.changed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const inboxID = text(data?.inboxID);
      const delivery = data?.delivery;
      if (!sessionID || !inboxID || !isInboxDelivery(delivery)) return event;
      return { ...event, inboxDelivery: { sessionID, id: inboxID, delivery } };
    }
    case "session.revert.staged": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      const messageID = text(record(data?.revert)?.messageID);
      if (!sessionID || !messageID) return event;
      return { ...event, revertStaged: { sessionID, messageID } };
    }
    case "session.revert.cleared": {
      const sessionID = text(record(event.data)?.sessionID);
      return sessionID ? { ...event, revertCleared: { sessionID } } : event;
    }
    case "session.revert.committed": {
      const data = record(event.data);
      const sessionID = text(data?.sessionID);
      if (!sessionID) return event;
      const to = text(data?.to);
      return { ...event, revertCommitted: { sessionID, ...(to ? { to } : {}) } };
    }
    default:
      return event;
  }
}

/**
 * Resultado de `generate.decisions` para el objetivo de sesión. El servidor
 * responde `{ data: { answers, cost, tokens } }`; el adaptador ya entrega el
 * `data`, así que aquí se lee la primera elección válida y se ignora el resto.
 */
function compactLogText(value: string, max = 120): string {
  const normalized = value.replace(/\s+/g, " ").trim();
  if (normalized.length <= max) return normalized;
  return `${normalized.slice(0, max - 1)}…`;
}

function structuredLogError(value: unknown): string | undefined {
  const error = record(value);
  if (!error) return text(value);
  const message = text(error.message);
  const kind = text(error.type);
  if (message && kind) return `${message} (${kind})`;
  return message ?? kind;
}

function logModelRef(value: unknown): string | undefined {
  const model = record(value);
  const providerID = text(model?.providerID);
  const id = text(model?.id);
  if (!providerID || !id) return undefined;
  return `${providerID}/${id}`;
}

function describeSessionLogEvent(
  type: string,
  data: Record<string, unknown> | null,
  error: string | undefined,
): string {
  const fail = error ? `: ${error}` : "";
  const message = text(data?.message);
  switch (type) {
    case "session.created": {
      const title = text(data?.title);
      return title ? `Sesión creada: ${compactLogText(title)}` : "Sesión creada";
    }
    case "session.renamed": {
      const title = text(data?.title);
      return title ? `Sesión renombrada: ${compactLogText(title)}` : "Sesión renombrada";
    }
    case "session.agent.selected": {
      const agent = text(data?.agent);
      return agent ? `Agente de sesión: ${agent}` : "Agente de sesión cambiado";
    }
    case "session.model.selected": {
      const model = logModelRef(data?.model);
      return model ? `Modelo de sesión: ${model}` : "Modelo de sesión cambiado";
    }
    case "session.moved":
      return "Sesión movida";
    case "session.archived":
      return "Sesión archivada";
    case "session.unarchived":
      return "Sesión desarchivada";
    case "session.viewed":
      return "Sesión vista";
    case "session.deleted":
      return "Sesión borrada";
    case "session.forked":
      return "Sesión bifurcada";
    case "session.metadata.updated":
      return "Metadatos de la sesión actualizados";
    case "session.permissions":
      return "Permisos de la sesión actualizados";
    case "session.instructions.updated":
      return "Instrucciones de la sesión actualizadas";
    case "session.execution.started":
      return "Ejecución iniciada";
    case "session.execution.succeeded":
      return "Ejecución completada";
    case "session.execution.failed":
      return `Ejecución fallida${fail}`;
    case "session.execution.interrupted":
      return "Ejecución interrumpida";
    case "session.synthetic": {
      const detail = text(data?.description) ?? text(data?.text);
      return detail ? `Mensaje sintético: ${compactLogText(detail)}` : "Mensaje sintético";
    }
    case "session.skill.activated": {
      const name = text(data?.name) ?? text(data?.id);
      return name ? `Skill activada: ${name}` : "Skill activada";
    }
    case "session.shell.started":
      return "Shell iniciada";
    case "session.shell.ended":
      return "Shell terminada";
    case "session.step.started": {
      const agent = text(data?.agent);
      return agent ? `Paso iniciado (${agent})` : "Paso iniciado";
    }
    case "session.step.first-token":
      return "Primer token del paso";
    case "session.step.streamed":
      return "Paso en streaming";
    case "session.step.ended": {
      const finish = text(data?.finish);
      return finish ? `Paso terminado (${finish})` : "Paso terminado";
    }
    case "session.step.failed":
      return `Paso fallido${fail}`;
    case "session.text.started":
      return "Texto iniciado";
    case "session.text.ended": {
      const content = text(data?.text);
      return content ? `Texto: ${compactLogText(content)}` : "Texto terminado";
    }
    case "session.reasoning.started":
      return "Razonamiento iniciado";
    case "session.reasoning.ended": {
      const content = text(data?.text);
      return content ? `Razonamiento: ${compactLogText(content)}` : "Razonamiento terminado";
    }
    case "session.tool.input.started": {
      const name = text(data?.name);
      return name ? `Herramienta preparada: ${name}` : "Herramienta preparada";
    }
    case "session.tool.input.ended":
      return "Entrada de herramienta terminada";
    case "session.tool.called":
      return "Llamada a herramienta";
    case "session.tool.durable":
      return "Estado de herramienta persistido";
    case "session.tool.success": {
      const id = text(data?.id);
      return id ? `Herramienta completada (${id})` : "Herramienta completada";
    }
    case "session.tool.failed": {
      const id = text(data?.id);
      return `Herramienta fallida${id ? ` (${id})` : ""}${fail}`;
    }
    case "session.retry.scheduled": {
      const attempt = count(data?.attempt);
      return `Reintento${attempt !== undefined ? ` ${attempt}` : ""} programado${fail}`;
    }
    case "session.compaction.started": {
      const reason = text(data?.reason);
      return reason ? `Compactación iniciada (${reason})` : "Compactación iniciada";
    }
    case "session.compaction.ended": {
      const reason = text(data?.reason);
      return reason ? `Compactación terminada (${reason})` : "Compactación terminada";
    }
    case "session.compaction.failed": {
      const reason = text(data?.reason);
      return `Compactación fallida${reason ? ` (${reason})` : ""}${fail}`;
    }
    case "session.revert.staged":
      return "Revert preparado";
    case "session.revert.cleared":
      return "Revert descartado";
    case "session.revert.committed":
      return "Revert aplicado";
    case "session.usage.recorded": {
      const source = text(data?.source);
      return source ? `Uso registrado (${source})` : "Uso registrado";
    }
    case "session.message.content.updated":
      return "Contenido del mensaje actualizado";
    default:
      if (error) return `${type}${fail}`;
      return message ? `${type}: ${compactLogText(message)}` : type;
  }
}

/**
 * Estrecha un `SessionLogItem` del stream `experimental.session.log` a una
 * línea legible. Los elementos desconocidos se muestran por su tipo en vez de
 * romper el stream; los que ni siquiera traen `type` se descartan.
 */
export function toSessionLogLine(payload: unknown): SessionLogLine | null {
  const item = record(payload);
  if (!item) return null;
  const type = text(item.type);
  if (!type) return null;
  const data = record(item.data);
  const durable = record(item.durable);
  const seq = count(durable?.seq) ?? count(item.seq) ?? null;
  const at = count(item.created) ?? null;
  const aggregateID = text(durable?.aggregateID) ?? text(item.aggregateID);
  const id =
    text(item.id) ??
    (aggregateID ? `${aggregateID}:${seq ?? "synced"}` : `${type}:${seq ?? at ?? "event"}`);
  const error = structuredLogError(data?.error);
  const hasError = data?.error !== undefined && data?.error !== null;
  const level: SessionLogLevel = sessionLogLevel(type, hasError);
  const message =
    type === "log.synced"
      ? `Log sincronizado${seq !== null ? ` hasta seq ${seq}` : ""}`
      : describeSessionLogEvent(type, data, error);
  return { id, type, level, message, at, seq };
}

export function toGoalDecisionResult(payload: unknown): GoalDecisionResult {
  const root = record(payload) ?? {};
  const answers = list(root.answers).flatMap((item) => {
    const answer = record(item);
    return answer ? [answer] : [];
  });
  const answer = answers.find((item) => item.name === GOAL_DECISION_NAME) ?? answers[0] ?? null;
  const choice = answer?.choice;
  const verdict =
    typeof choice === "string" && (GOAL_VERDICTS as readonly string[]).includes(choice)
      ? (choice as GoalVerdict)
      : null;
  const tokens = record(root.tokens) ?? {};
  const failure =
    answer?.type === "error"
      ? (text(answer.message) ?? text(answer.reason) ?? "El evaluador falló")
      : answer === null
        ? "El evaluador no devolvió ninguna decisión"
        : null;
  return {
    verdict,
    confidence: count(answer?.confidence) ?? null,
    cost: count(root.cost) ?? 0,
    tokens: {
      input: count(tokens.input) ?? 0,
      output: count(tokens.output) ?? 0,
    },
    error: verdict ? null : (failure ?? "El evaluador no eligió una opción válida"),
  };
}
