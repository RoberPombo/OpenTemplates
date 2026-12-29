// oxlint-disable jsx-a11y/prefer-tag-over-role -- El textarea del composer es un combobox con aria-activedescendant.
import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { ModelPolicy, Workspace } from "../../types";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { folderName, formatDuration } from "../../domain/shared";
import {
  detectSlashTrigger,
  filterChatMenu,
  stripSlashTrigger,
  type ChatMenuItem,
} from "../../domain/chat/commands";
import type { ChatMessage, ToolActivity } from "../../domain/chat/messages";
import { splitRevertedMessages } from "../../domain/chat/revert";
import type { SessionProfile } from "../../domain/chat/sessions";
import { useChat } from "../hooks/useChat";
import { useCommandAction } from "../context/CommandActions";
import { Markdown } from "./Markdown";
import { ModelInfoCard } from "./ModelInfoCard";
import { RequestDock } from "./RequestDock";
import { QueuedMessages } from "./QueuedMessages";
import { RevertedMessages } from "./RevertedMessages";
import { GoalChip } from "./GoalChip";
import { GoalDialog } from "./GoalDialog";
import { HandoffDialog } from "./HandoffDialog";
import { DelegateDialog } from "./DelegateDialog";
import { DelegationsPanel } from "./DelegationsPanel";
import { TodoPill } from "./TodoPill";
import { SLASH_MENU_ID, SlashMenu, slashOptionId } from "./SlashMenu";
import { AsyncSearchableSelect, Select } from "./ui";

type Props = {
  client: ChatServer;
  workspace: Workspace;
  /** Nombre del repo; el chip de proyecto no debe mostrar la carpeta del worktree. */
  projectName?: string;
  /** Ámbito de sesiones (huella del contexto/perfil). */
  scope?: string;
  /** Perfil activo que se guarda en la metadata de las sesiones nuevas. */
  profile?: SessionProfile | null;
  /** Política de modelos por agente/fase del perfil activo. */
  modelPolicy?: ModelPolicy | null;
  /** Agente elegido en la cabecera; fuerza la selección del chat al cambiar. */
  agentForce?: { id: string; nonce: number } | null;
  onSessionChange?: (sessionId: string | null) => void;
  /** Actividad terminada sin foco, para marcarla en el sidebar. */
  onWorkspaceActivity?: (workspaceId: string) => void;
  /** Sesión que debe abrirse (p. ej. una corrida de la carrera). */
  openSessionId?: string | null;
  onSessionOpened?: () => void;
  /** Sesión ya creada por la app (coordinador); evita crear otra al montar. */
  initialSessionId?: string | null;
  /** Huella del contexto activo, para leases de actividad. */
  contextHash?: string | null;
};

const EFFORT_LABELS: Record<string, string> = {
  none: "sin razonamiento",
  minimal: "mínimo",
  low: "bajo",
  medium: "medio",
  high: "alto",
  xhigh: "muy alto",
  max: "máximo",
};

function effortLabel(id: string) {
  return EFFORT_LABELS[id] ?? id;
}

export function Chat({
  client,
  workspace,
  projectName,
  scope,
  profile,
  modelPolicy,
  agentForce,
  onSessionChange,
  onWorkspaceActivity,
  openSessionId,
  onSessionOpened,
  initialSessionId,
  contextHash,
}: Props) {
  const {
    sessionId,
    messages,
    todos,
    permissions,
    forms,
    revertMessageID,
    revertBusy,
    revertError,
    requestError,
    requestBusy,
    inbox,
    inboxBusy,
    inboxError,
    goal,
    goalError,
    decisionModel,
    input,
    setInput,
    models,
    catalogLoading,
    agents,
    commands,
    skills,
    command,
    selectedSkills,
    streaming,
    busy,
    liveTools,
    branch,
    modelChoice,
    agentChoice,
    effectiveVariant,
    error,
    selectedModel,
    modelGroups,
    modelName,
    agentName,
    canSend,
    chooseModel,
    chooseVariant,
    chooseAgent,
    chooseCommand,
    clearCommand,
    chooseSkill,
    removeSkill,
    send,
    stop,
    rewindToMessage,
    restoreRevert,
    newConversation,
    exportSession,
    forkSession,
    replyPermission,
    replyForm,
    cancelForm,
    editInboxItem,
    removeInboxItem,
    changeInboxDelivery,
    saveGoal,
    pauseGoal,
    resumeGoal,
    removeGoal,
    handoff,
    delegations,
    delegate,
    cancelDelegation,
    retryDelivery,
    canDelegate,
    delegateBlockReason,
    delegationDepth,
    delegationError,
    selectSession,
  } = useChat({
    client,
    workspace,
    scope,
    profile,
    modelPolicy,
    agentForce,
    onSessionChange,
    onWorkspaceActivity,
    openSessionId,
    onSessionOpened,
    initialSessionId,
    contextHash,
  });

  const bottomRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const [goalOpen, setGoalOpen] = useState(false);
  const [handoffOpen, setHandoffOpen] = useState(false);
  const [delegateOpen, setDelegateOpen] = useState(false);
  const [caret, setCaret] = useState(0);
  const [menuStart, setMenuStart] = useState<number | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);
  const [pendingCaret, setPendingCaret] = useState<number | null>(null);

  const trigger = useMemo(() => detectSlashTrigger(input, caret), [input, caret]);
  const menuOpen = trigger !== null && menuStart === trigger.start;
  const menuGroups = useMemo(
    () => filterChatMenu(commands, skills, trigger?.query ?? ""),
    [commands, skills, trigger?.query],
  );
  const menuItems = useMemo(() => menuGroups.flatMap((group) => group.items), [menuGroups]);
  const activeItem =
    menuItems.length === 0
      ? null
      : (menuItems[Math.min(activeIndex, menuItems.length - 1)] ?? null);
  const resultCount = menuItems.length;
  const resultLabel =
    resultCount === 0
      ? "Sin resultados"
      : `${resultCount} ${resultCount === 1 ? "resultado" : "resultados"}${
          trigger?.query ? ` para «${trigger.query}»` : ""
        }`;

  useEffect(() => {
    if (pendingCaret === null) return;
    const element = textareaRef.current;
    if (!element) return;
    element.focus();
    element.setSelectionRange(pendingCaret, pendingCaret);
    setPendingCaret(null);
    // `input` y `pendingCaret` se actualizan juntos al elegir del menú: el
    // efecto se dispara con `pendingCaret`, que es lo único que lee.
  }, [pendingCaret]);

  const chooseMenuItem = useCallback(
    (item: ChatMenuItem) => {
      if (!trigger) return;
      setInput(stripSlashTrigger(input, trigger));
      setCaret(trigger.start);
      setPendingCaret(trigger.start);
      if (item.kind === "command") chooseCommand(item.command);
      else chooseSkill(item.skill);
      setMenuStart(null);
      setActiveIndex(0);
    },
    [chooseCommand, chooseSkill, input, setInput, trigger],
  );

  function syncTrigger(value: string, position: number) {
    const next = detectSlashTrigger(value, position);
    setMenuStart(next ? next.start : null);
    if (next) setActiveIndex(0);
  }

  function handleComposerKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (menuOpen) {
      if (event.key === "Escape") {
        event.preventDefault();
        setMenuStart(null);
        return;
      }
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActiveIndex((prev) => (menuItems.length === 0 ? 0 : (prev + 1) % menuItems.length));
        return;
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        setActiveIndex((prev) =>
          menuItems.length === 0 ? 0 : (prev - 1 + menuItems.length) % menuItems.length,
        );
        return;
      }
      if (event.key === "Enter" && !event.shiftKey) {
        event.preventDefault();
        if (activeItem) chooseMenuItem(activeItem);
        else {
          setMenuStart(null);
          void send();
        }
        return;
      }
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void send();
    }
  }

  useEffect(() => {
    // Sincroniza el scroll con el DOM; las dependencias son los disparadores
    // (mensajes nuevos y cambios de streaming), no valores que el efecto lea.
    bottomRef.current?.scrollIntoView({ block: "end" });
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- disparadores de scroll
  }, [messages, streaming, busy]);

  useEffect(() => {
    const element = textareaRef.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${Math.min(element.scrollHeight, 180)}px`;
    // Redimensiona el textarea cuando cambia el texto; `input` es el disparador
    // y el alto se mide en el DOM, no en estado de React.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- disparador de resize
  }, [input]);

  const handoffBlocked = !sessionId || busy || Boolean(revertMessageID) || inbox.length > 0;
  const handoffTitle = !sessionId
    ? "Abre una sesión para hacer handoff"
    : busy
      ? "Espera a que termine el turno para hacer handoff"
      : revertMessageID
        ? "Restaura la conversación rebobinada antes de hacer handoff"
        : inbox.length > 0
          ? "Resuelve los mensajes pendientes antes de hacer handoff"
          : "Pasar la conversación a otro modelo o agente";

  const folder = projectName ?? folderName(workspace.projectPath);
  const { visible: visibleMessages, reverted: revertedMessages } = splitRevertedMessages(
    messages,
    revertMessageID,
  );
  const variants = selectedModel?.variants ?? [];
  const modelSelectOptions = useMemo(
    () =>
      modelGroups.map(([provider, list]) => ({
        label: provider,
        options: list.map((model) => ({
          value: model.key,
          label: model.name,
          description: `${model.providerID} · ${model.id}`,
          searchText: `${model.providerID} ${model.id}`,
          tooltip: model.details ? <ModelInfoCard details={model.details} /> : undefined,
        })),
      })),
    [modelGroups],
  );
  const variantSelectOptions = useMemo(
    () => (selectedModel?.variants ?? []).map((id) => ({ value: id, label: effortLabel(id) })),
    [selectedModel],
  );
  const agentSelectOptions = useMemo(
    () => agents.map((agent) => ({ value: agent.id, label: agent.name })),
    [agents],
  );

  useCommandAction("session.new", newConversation, !busy, "Espera a que termine el turno.");
  useCommandAction("session.stop", () => void stop(), busy, "No hay ningún turno en curso.");
  useCommandAction(
    "session.export",
    () => {
      if (sessionId) void exportSession(sessionId, true);
    },
    Boolean(sessionId),
    "Abre una sesión para poder exportarla.",
  );
  useCommandAction(
    "session.export-markdown",
    () => {
      if (sessionId) void exportSession(sessionId, true, "markdown");
    },
    Boolean(sessionId),
    "Abre una sesión para poder exportarla.",
  );
  useCommandAction(
    "session.goal",
    () => setGoalOpen(true),
    Boolean(sessionId),
    "Abre una sesión para definir su objetivo.",
  );

  return (
    <div className="chat-shell">
      <section className="chat">
        <div className="messages">
          {visibleMessages.length === 0 && streaming.length === 0 && (
            <div className="empty-chat">
              <p>Pregunta, planifica o pide cambios en {workspace.name}.</p>
              <p className="muted small-text">
                {workspace.mcpNames.length} MCPs · {workspace.skills.length} skills ·{" "}
                {workspace.agents.length} agentes
              </p>
            </div>
          )}

          {visibleMessages.map((message) => (
            <MessageRow
              key={message.id}
              message={message}
              model={modelName(message.model)}
              agent={agentName(message.agent)}
              canFork={!busy && Boolean(sessionId)}
              onFork={(id) => {
                if (sessionId) void forkSession(sessionId, id);
              }}
              canRewind={!busy && !revertBusy && Boolean(sessionId)}
              onRewind={(target) => void rewindToMessage(target)}
            />
          ))}

          {streaming.map((part) => (
            <article key={`stream-${part.id}`} className="msg assistant streaming">
              {part.reasoning && (
                <details className="reasoning">
                  <summary>Razonamiento</summary>
                  <Markdown text={part.reasoning} />
                </details>
              )}
              {part.text ? <Markdown text={part.text} /> : null}
              <MessageMeta
                model={selectedModel?.name ?? ""}
                agent={agentName(agentChoice)}
                status={
                  part.text
                    ? "escribiendo…"
                    : liveTools > 0
                      ? `ejecutando ${liveTools} comando${liveTools === 1 ? "" : "s"}…`
                      : "pensando…"
                }
              />
            </article>
          ))}

          {busy && streaming.length === 0 && (
            <article className="msg assistant streaming">
              <div className="thinking">
                {liveTools > 0
                  ? `Ejecutando ${liveTools} comando${liveTools === 1 ? "" : "s"}…`
                  : "Pensando…"}
              </div>
            </article>
          )}
          <div ref={bottomRef} />
        </div>

        {error && <div className="inline-error">{error}</div>}
        {revertError && <div className="inline-error">{revertError}</div>}
        {delegationError && !delegateOpen && <div className="inline-error">{delegationError}</div>}

        {revertMessageID && (
          <RevertedMessages
            hiddenCount={revertedMessages.length}
            busy={revertBusy}
            onRestore={() => void restoreRevert()}
          />
        )}

        <QueuedMessages
          inbox={inbox}
          busy={inboxBusy}
          error={inboxError}
          onEdit={(item) => void editInboxItem(item)}
          onRemove={(item) => void removeInboxItem(item.id)}
          onChangeDelivery={(item, delivery) => void changeInboxDelivery(item.id, delivery)}
        />

        <RequestDock
          permissions={permissions}
          forms={forms}
          busy={requestBusy}
          error={requestError}
          onPermission={(request, decision, note) => void replyPermission(request, decision, note)}
          onFormReply={(form, answer) => void replyForm(form, answer)}
          onFormCancel={(form) => void cancelForm(form)}
        />

        <DelegationsPanel
          delegations={delegations}
          agents={agents}
          onOpenSession={selectSession}
          onCancel={(id) => void cancelDelegation(id)}
          onRetryDelivery={(id) => void retryDelivery(id)}
        />

        <form
          className="composer"
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          <div className="composer-card">
            <div className="composer-project">
              <span className="context-chip" title={`Proyecto: ${workspace.projectPath}`}>
                <FolderIcon />
                <span className="context-key">Proyecto</span>
                <span className="context-label">{folder}</span>
              </span>
              {branch && (
                <span className="context-chip branch" title={`Rama ${branch}`}>
                  <BranchIcon />
                  <span className="context-key">Rama</span>
                  <span className="context-label">{branch}</span>
                </span>
              )}
            </div>
            {(command || selectedSkills.length > 0) && (
              <div className="composer-tokens">
                {command && (
                  <span className="composer-token command">
                    <TerminalIcon />
                    <span className="composer-token-name">/{command.name}</span>
                    <button
                      type="button"
                      className="composer-token-remove"
                      aria-label={`Quitar comando /${command.name}`}
                      onClick={clearCommand}
                    >
                      <CloseIcon />
                    </button>
                  </span>
                )}
                {selectedSkills.map((skill) => (
                  <span className="composer-token skill" key={skill.id}>
                    <SparkIcon />
                    <span className="composer-token-name">{skill.name}</span>
                    <button
                      type="button"
                      className="composer-token-remove"
                      aria-label={`Quitar skill ${skill.name}`}
                      onClick={() => removeSkill(skill.id)}
                    >
                      <CloseIcon />
                    </button>
                  </span>
                ))}
              </div>
            )}
            {menuOpen && (
              <SlashMenu
                groups={menuGroups}
                activeKey={activeItem?.key ?? null}
                query={trigger?.query ?? ""}
                onHover={(key) => {
                  const index = menuItems.findIndex((item) => item.key === key);
                  if (index >= 0) setActiveIndex(index);
                }}
                onChoose={chooseMenuItem}
              />
            )}
            <output className="sr-only" aria-live="polite">
              {menuOpen ? resultLabel : ""}
            </output>
            <textarea
              ref={textareaRef}
              value={input}
              rows={1}
              role="combobox"
              aria-label="Mensaje"
              aria-expanded={menuOpen}
              aria-autocomplete="list"
              aria-controls={menuOpen ? SLASH_MENU_ID : undefined}
              aria-activedescendant={
                menuOpen && activeItem ? slashOptionId(activeItem.key) : undefined
              }
              placeholder={
                sessionId
                  ? "Planifica, construye o pregunta. @ menciona archivos, / comandos y skills"
                  : "Preparando sesión…"
              }
              onChange={(event) => {
                const value = event.target.value;
                const position = event.target.selectionStart ?? value.length;
                setInput(value);
                setCaret(position);
                syncTrigger(value, position);
              }}
              onSelect={(event) => setCaret(event.currentTarget.selectionStart ?? 0)}
              onClick={(event) => setCaret(event.currentTarget.selectionStart ?? 0)}
              onKeyDown={handleComposerKeyDown}
            />
            <div className="composer-bar">
              <div className="composer-context">
                <button
                  type="button"
                  className="composer-icon"
                  title="Nueva conversación"
                  aria-label="Nueva conversación"
                  onClick={newConversation}
                  disabled={busy}
                >
                  <PlusIcon />
                </button>
                {workspace.experimentalTodo && todos && todos.length > 0 && (
                  <TodoPill todos={todos} />
                )}
                {goal ? (
                  <GoalChip goal={goal} onOpen={() => setGoalOpen(true)} />
                ) : (
                  <button
                    type="button"
                    className="composer-icon"
                    title="Definir un objetivo para la sesión"
                    aria-label="Definir un objetivo para la sesión"
                    onClick={() => setGoalOpen(true)}
                    disabled={busy || !sessionId}
                  >
                    <GoalIcon />
                  </button>
                )}
              </div>

              <div className="composer-controls">
                <button
                  type="button"
                  className="composer-icon"
                  title={
                    delegateBlockReason ??
                    "Delegar una tarea acotada a una sesión hija en el mismo worktree"
                  }
                  aria-label="Delegar"
                  onClick={() => setDelegateOpen(true)}
                  disabled={!canDelegate}
                >
                  <DelegateIcon />
                </button>
                <button
                  type="button"
                  className="composer-icon"
                  title={handoffTitle}
                  aria-label="Handoff"
                  onClick={() => setHandoffOpen(true)}
                  disabled={handoffBlocked}
                >
                  <HandoffIcon />
                </button>

                <div className="select-chip" title="Modelo">
                  <SparkIcon />
                  <AsyncSearchableSelect
                    aria-label="Modelo"
                    value={modelChoice}
                    placeholder={
                      models.length === 0
                        ? catalogLoading
                          ? "Cargando modelos…"
                          : "Sin modelos disponibles"
                        : "Buscar modelo…"
                    }
                    disabled={models.length === 0 || busy}
                    options={modelSelectOptions}
                    variant="chip"
                    onValueChange={chooseModel}
                  />
                </div>

                {variants.length > 0 && (
                  <div className="select-chip" title="Razonamiento">
                    <BrainIcon />
                    <Select
                      aria-label="Razonamiento"
                      value={effectiveVariant || ""}
                      placeholder="predeterminado"
                      disabled={busy}
                      options={variantSelectOptions}
                      variant="chip"
                      onValueChange={chooseVariant}
                    />
                  </div>
                )}

                <div className="select-chip" title="Agente">
                  <AgentIcon />
                  <Select
                    aria-label="Agente"
                    value={agentChoice}
                    placeholder="Cargando agentes…"
                    disabled={agents.length === 0 || busy}
                    options={agentSelectOptions}
                    variant="chip"
                    onValueChange={chooseAgent}
                  />
                </div>

                {busy && (
                  <button
                    type="button"
                    className="send-button stop"
                    title="Parar"
                    aria-label="Parar"
                    onClick={() => void stop()}
                  >
                    <StopIcon />
                  </button>
                )}
                <button
                  type="submit"
                  className="send-button"
                  title={busy ? "Enviar como mensaje pendiente" : "Enviar"}
                  aria-label="Enviar"
                  disabled={!canSend}
                >
                  <ArrowUpIcon />
                </button>
              </div>
            </div>
          </div>
        </form>
      </section>
      {goalOpen && (
        <GoalDialog
          goal={goal}
          decisionModel={decisionModel}
          error={goalError}
          onSave={saveGoal}
          onPause={pauseGoal}
          onResume={resumeGoal}
          onRemove={() => {
            removeGoal();
            setGoalOpen(false);
          }}
          onClose={() => setGoalOpen(false)}
        />
      )}
      {handoffOpen && (
        <HandoffDialog
          models={models}
          agents={agents}
          modelPolicy={modelPolicy}
          initialModelKey={modelChoice}
          initialAgentId={agentChoice}
          onConfirm={handoff}
          onClose={() => setHandoffOpen(false)}
        />
      )}
      {delegateOpen && (
        <DelegateDialog
          models={models}
          agents={agents}
          modelPolicy={modelPolicy}
          initialModelKey={modelChoice}
          initialAgentId={agentChoice}
          depth={delegationDepth}
          onConfirm={delegate}
          onClose={() => setDelegateOpen(false)}
        />
      )}
    </div>
  );
}

const MessageRow = memo(function MessageRow({
  message,
  model,
  agent,
  canFork,
  onFork,
  canRewind,
  onRewind,
}: {
  message: ChatMessage;
  model: string;
  agent: string;
  canFork: boolean;
  onFork: (id: string) => void;
  canRewind: boolean;
  onRewind: (message: ChatMessage) => void;
}) {
  return (
    <article className={`msg ${message.role}`}>
      {message.role === "user" ? (
        <div className="user-bubble">
          <Markdown text={message.text} />
        </div>
      ) : (
        <>
          {message.tools.length > 0 && <Activity tools={message.tools} />}
          {message.reasoning && (
            <details className="reasoning">
              <summary>Razonamiento</summary>
              <Markdown text={message.reasoning} />
            </details>
          )}
          {message.text && <Markdown text={message.text} />}
          <MessageMeta
            model={model}
            agent={agent}
            duration={formatDuration((message.completed ?? 0) - message.created)}
          />
        </>
      )}
      {message.role === "user" && (
        <button
          type="button"
          className="msg-fork"
          title="Oculta este mensaje y los posteriores para probar otro prompt; tus ficheros no cambian"
          disabled={!canRewind}
          onClick={() => onRewind(message)}
        >
          Rebobinar aquí
        </button>
      )}
      <button
        type="button"
        className="msg-fork"
        title="Bifurca la sesión con el historial anterior a este mensaje"
        disabled={!canFork}
        onClick={() => onFork(message.id)}
      >
        Continuar desde aquí
      </button>
    </article>
  );
});

function Activity({ tools }: { tools: ToolActivity[] }) {
  const count = tools.length;
  return (
    <details className="activity">
      <summary>
        <span className="activity-chevron" aria-hidden="true">
          ›
        </span>
        Actividad
        <span className="muted">
          · {count} comando{count === 1 ? "" : "s"} ejecutado{count === 1 ? "" : "s"}
        </span>
      </summary>
      <ul>
        {tools.map((tool) => (
          <li key={tool.id} className={hasCodeDetails(tool) ? "activity-execute" : undefined}>
            <span className="tool-row">
              <span className={`tool-status ${tool.status}`} aria-hidden="true" />
              <span className="tool-name">{tool.name}</span>
              {tool.detail && <code>{tool.detail}</code>}
              {tool.calls && tool.calls.length > 0 && (
                <span className="muted">
                  · {tool.calls.length} llamada{tool.calls.length === 1 ? "" : "s"}
                </span>
              )}
            </span>
            {tool.calls && tool.calls.length > 0 && (
              <details className="tool-calls">
                <summary>Llamadas</summary>
                <ul>
                  {tool.calls.map((call) => (
                    <li key={call.id}>
                      <span className={`tool-status ${call.status}`} aria-hidden="true" />
                      <span className="tool-name">{call.name}</span>
                      {call.detail && <code>{call.detail}</code>}
                    </li>
                  ))}
                </ul>
              </details>
            )}
            {tool.code && (
              <details className="tool-code">
                <summary>Código</summary>
                <CodeBlock text={tool.code} />
              </details>
            )}
            {tool.result && (
              <details className="tool-result">
                <summary>Resultado{tool.truncated ? " (recortado)" : ""}</summary>
                <CodeBlock text={tool.result} />
              </details>
            )}
          </li>
        ))}
      </ul>
    </details>
  );
}

function hasCodeDetails(tool: ToolActivity): boolean {
  return Boolean(tool.code || tool.result || (tool.calls && tool.calls.length > 0));
}

/** Tope de texto en el DOM para un script o un resultado de Code Mode. */
const CODE_PREVIEW_LIMIT = 12_000;

function CodeBlock({ text }: { text: string }) {
  const clipped = text.length > CODE_PREVIEW_LIMIT;
  return (
    <>
      <pre>
        <code>{clipped ? `${text.slice(0, CODE_PREVIEW_LIMIT)}\n…` : text}</code>
      </pre>
      {clipped && <p className="muted small-text">Recortado para la vista.</p>}
    </>
  );
}

function MessageMeta({
  model,
  agent,
  duration,
  status,
}: {
  model: string;
  agent: string;
  duration?: string;
  status?: string;
}) {
  return (
    <div className="msg-meta">
      <TerminalIcon />
      {model && <span>{model}</span>}
      {agent && (
        <>
          {model && <span className="meta-dot">·</span>}
          <span>{agent}</span>
        </>
      )}
      {duration && (
        <>
          {(model || agent) && <span className="meta-dot">·</span>}
          <span>{duration}</span>
        </>
      )}
      {status && (
        <>
          {(model || agent) && <span className="meta-dot">·</span>}
          <span>{status}</span>
        </>
      )}
    </div>
  );
}

function iconProps() {
  return {
    width: 13,
    height: 13,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
}

function FolderIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" />
    </svg>
  );
}

function BranchIcon() {
  return (
    <svg {...iconProps()}>
      <circle cx="6" cy="5" r="2.2" />
      <circle cx="6" cy="19" r="2.2" />
      <circle cx="18" cy="7" r="2.2" />
      <path d="M6 7.2v9.6M8.2 5H14a4 4 0 0 1 4 4v0" />
    </svg>
  );
}

function SparkIcon() {
  return (
    <svg {...iconProps()}>
      <path d="m12 3 1.8 4.9L19 9.7l-4.2 3 1.3 5.1L12 15l-4.1 2.8 1.3-5.1L5 9.7l5.2-1.8Z" />
    </svg>
  );
}

function BrainIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M9.5 4a3 3 0 0 0-3 3 3 3 0 0 0-1 5.5A3 3 0 0 0 9 17a3 3 0 0 0 3-2.2V6.5A2.5 2.5 0 0 0 9.5 4Z" />
      <path d="M14.5 4a3 3 0 0 1 3 3 3 3 0 0 1 1 5.5A3 3 0 0 1 15 17a3 3 0 0 1-3-2.2V6.5A2.5 2.5 0 0 1 14.5 4Z" />
    </svg>
  );
}

function AgentIcon() {
  return (
    <svg {...iconProps()}>
      <rect x="4" y="7" width="16" height="12" rx="3" />
      <path d="M9 3v4M15 3v4M9 13h.01M15 13h.01" />
    </svg>
  );
}

function TerminalIcon() {
  return (
    <svg {...iconProps()}>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="m7 9 3 3-3 3M13 15h4" />
    </svg>
  );
}

function PlusIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M12 5v14M5 12h14" />
    </svg>
  );
}
function GoalIcon() {
  return (
    <svg {...iconProps()}>
      <circle cx="12" cy="12" r="8" />
      <circle cx="12" cy="12" r="3" />
    </svg>
  );
}

function HandoffIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M4 8h13M13 4l4 4-4 4M20 16H7M11 12l-4 4 4 4" />
    </svg>
  );
}

function DelegateIcon() {
  return (
    <svg {...iconProps()}>
      <circle cx="6" cy="6" r="2.5" />
      <circle cx="18" cy="18" r="2.5" />
      <path d="M8.5 6H14a4 4 0 0 1 4 4v5.5M11 16l3 2.5-3 2.5" />
    </svg>
  );
}

function CloseIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M6 6l12 12M18 6 6 18" />
    </svg>
  );
}

function ArrowUpIcon() {
  return (
    <svg {...iconProps()}>
      <path d="M12 19V5M6 11l6-6 6 6" />
    </svg>
  );
}

function StopIcon() {
  return (
    <svg {...iconProps()}>
      <rect x="7" y="7" width="10" height="10" rx="1.5" fill="currentColor" stroke="none" />
    </svg>
  );
}
