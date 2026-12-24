/**
 * Adaptador del servidor opencode: construye el cliente HTTP con auth básica,
 * estrecha los payloads en la frontera y lo expone como `ChatServer` para la
 * presentación. Aquí termina todo conocimiento del SDK.
 */
import { OpenCode } from "@opencode/client";
import type { ChatServer } from "../domain/repositories/ChatGateway";
import { sanitizeTransfer } from "../domain/chat/transfer";
import type { ServerInfo } from "../types";
import { createCatalogEtagFetch } from "./catalogEtagFetch";
import {
  toAgentForms,
  toCatalogAgents,
  toCatalogModels,
  toChatCommands,
  toChatSkills,
  toFileChangeSummaries,
  toFileChanges,
  toFileContent,
  toFileTreeEntries,
  toGoalDecisionResult,
  toMcpServerStatuses,
  toPermissionRequests,
  toQueuedMessage,
  toQueuedMessages,
  toRawSessionSummaries,
  toServerEvent,
  toSessionAssetList,
  toSessionContextRaw,
  toSessionContextUsage,
  toSessionLogLine,
  toSessionMessages,
  toSessionRevert,
  toSessionTransfer,
  toUsageLimits,
  toWorkspaceStats,
} from "./opencodePayloads";

export function createChatGateway(server: ServerInfo): ChatServer {
  const token = btoa(`opencode:${server.password}`);
  const sdk = OpenCode.make({
    baseUrl: server.baseUrl,
    headers: { authorization: `Basic ${token}` },
    fetch: createCatalogEtagFetch({ baseUrl: server.baseUrl }),
  });

  return {
    session: {
      // La metadata es opaca para el dominio; el SDK la tipa como JSON.
      create: (input) => sdk.session.create(input as Parameters<typeof sdk.session.create>[0]),
      get: async (input) => {
        const session = await sdk.session.get(input);
        return {
          projectID: session.projectID,
          cost: session.cost,
          tokens: { input: session.tokens?.input ?? 0, output: session.tokens?.output ?? 0 },
          outcome: session.outcome ?? null,
          idle: session.time?.idle !== undefined,
          agent: session.agent ?? null,
          metadata: session.metadata ?? null,
          revertMessageID:
            typeof session.revert?.messageID === "string" ? session.revert.messageID : null,
        };
      },
      diff: async (input) => ({
        data: toFileChanges(await sdk.session.diff(input)),
      }),
      stats: async (input) => ({
        data: toWorkspaceStats(await sdk.session.stats(input)),
      }),
      prompt: async (input) => toQueuedMessage(await sdk.session.prompt(input)),
      command: (input) => sdk.session.command(input),
      interrupt: (input) => sdk.session.interrupt(input),
      switchModel: (input) => sdk.session.switchModel(input),
      switchAgent: (input) => sdk.session.switchAgent(input),
      update: (input) => sdk.session.update(input),
      remove: (input) => sdk.session.remove(input),
      // El sanitize del servidor sustituye todos los textos por
      // `[redacted:...]`: la sesión deja de ser legible. Se pide siempre en
      // crudo y se sanea en dominio, que conserva el contenido y quita rutas y
      // credenciales.
      export: async (input) => {
        const transfer = toSessionTransfer(
          await sdk.session.export({ sessionID: input.sessionID, sanitize: false }),
        );
        return input.sanitize === false ? transfer : sanitizeTransfer(transfer);
      },
      import: async (input) => {
        // El SDK tipa `info` con la sesión completa; el import solo necesita
        // los campos del fichero (el servidor rellena proyecto y tiempos).
        const session = await sdk.session.import(
          input as unknown as Parameters<typeof sdk.session.import>[0],
        );
        return { id: session.id };
      },
      // Los endpoints de contexto son experimentales y solo existen en
      // servidores 2.6+; si fallan (404, método ausente) el inspector sigue
      // funcionando sin desglose.
      contextUsage: async (input) => {
        try {
          return toSessionContextUsage(await sdk.experimental.session.contextUsage(input));
        } catch {
          return null;
        }
      },
      contextRaw: async (input) => {
        try {
          return toSessionContextRaw(await sdk.experimental.session.contextRaw(input));
        } catch {
          return null;
        }
      },
      fork: (input) => sdk.session.fork(input),
      revert: {
        stage: async (input) => toSessionRevert(await sdk.session.revert.stage(input)),
        clear: (input) => sdk.session.revert.clear(input),
        commit: (input) => sdk.session.revert.commit(input),
      },
      list: async (input) => ({
        data: toRawSessionSummaries((await sdk.session.list(input)).data),
      }),
      async *log(input) {
        const { signal, ...query } = input;
        if (signal?.aborted) return;
        try {
          for await (const item of sdk.experimental.session.log(
            query,
            signal ? { signal } : undefined,
          )) {
            if (signal?.aborted) return;
            const line = toSessionLogLine(item);
            if (line) yield line;
          }
        } catch (error) {
          if (signal?.aborted) return;
          throw error;
        }
      },
    },
    message: {
      list: async (input) => {
        const response = await sdk.message.list(input);
        return {
          data: toSessionMessages(response.data),
          cursor: response.cursor,
        };
      },
    },
    project: {
      list: async () => ({
        data: (await sdk.project.list()).map((project) => ({
          id: project.id,
          canonical: project.canonical,
        })),
      }),
    },
    worktree: {
      list: async (input) => ({
        data: (await sdk.worktree.list(input)).map((item) => ({ directory: item.directory })),
      }),
      create: (input) => sdk.worktree.create(input),
      remove: (input) => sdk.worktree.remove(input),
    },
    model: {
      list: async (input) => ({
        data: toCatalogModels((await sdk.model.list(input)).data),
      }),
      default: (input) => sdk.model.default(input),
    },
    agent: {
      list: async (input) => ({
        data: toCatalogAgents((await sdk.agent.list(input)).data),
      }),
    },
    command: {
      list: async (input) => ({
        data: toChatCommands((await sdk.command.list(input)).data),
      }),
    },
    skill: {
      list: async (input) => ({
        data: toChatSkills((await sdk.skill.list(input)).data),
      }),
    },
    vcs: {
      get: (input) => sdk.vcs.get(input),
      status: async (input) => ({
        data: toFileChangeSummaries((await sdk.vcs.status(input)).data),
      }),
      diff: async (input) => ({
        data: toFileChanges((await sdk.vcs.diff(input)).data),
      }),
    },
    file: {
      list: async (input) => ({
        data: toFileTreeEntries((await sdk.file.list(input)).data),
      }),
      find: async (input) => ({
        data: toFileTreeEntries((await sdk.file.find(input)).data),
      }),
      read: async (input) => ({
        data: toFileContent(await sdk.file.read(input)),
      }),
    },
    asset: {
      list: async (input) => toSessionAssetList(await sdk.experimental.session.asset(input)),
      // El contenido se descarga por `blobID` con `experimental.blob.content`.
      content: async (input) => sdk.experimental.blob.content(input),
    },
    usage: {
      limits: async () => ({ data: toUsageLimits((await sdk.usage.limits()).data) }),
    },
    permission: {
      list: async (input) => ({
        data: toPermissionRequests(await sdk.permission.list(input)),
      }),
      reply: (input) => sdk.permission.reply(input),
    },
    inbox: {
      list: async (input) => toQueuedMessages(await sdk.session.inbox.list(input)),
      cancel: (input) => sdk.session.inbox.cancel(input),
      update: (input) => sdk.session.inbox.update(input),
    },
    form: {
      list: async (input) => ({
        data: toAgentForms(await sdk.session.form.list(input)),
      }),
      reply: (input) => sdk.session.form.reply(input),
      cancel: (input) => sdk.session.form.cancel(input),
    },
    mcp: {
      list: async (input) => ({
        data: toMcpServerStatuses(await sdk.mcp.list(input)),
      }),
      // El SDK tipa `mcp.add` con una unión discriminada experimental, pero la
      // app reenvía la config opaca que devuelve mcp.list (McpInfo.config). La
      // coerción vive aquí, en la frontera.
      add: (input) => sdk.mcp.add(input as Parameters<typeof sdk.mcp.add>[0]),
      remove: (input) => sdk.mcp.remove(input),
      // Conectar/desconectar en caliente vive en `experimental.mcp`; los
      // métodos de `mcp` están deprecados en el SDK 2.3.2.
      connect: (input) => sdk.experimental.mcp.connect(input),
      disconnect: (input) => sdk.experimental.mcp.disconnect(input),
    },
    generate: {
      // `generate.decisions` exige un modelo con capacidad de decisión; el
      // modelo de chat de la sesión se rechaza (UnsupportedModelError). El
      // modelo llega ya elegido por el hook desde `model.list({types})`.
      decisions: async (input) => ({
        data: toGoalDecisionResult(await sdk.experimental.generate.decisions(input)),
      }),
      text: (input) => sdk.experimental.generate.text(input),
    },
    location: sdk.location,
    event: {
      async *subscribe(input) {
        for await (const event of sdk.event.subscribe(input)) {
          yield toServerEvent(event);
        }
      },
    },
  };
}
