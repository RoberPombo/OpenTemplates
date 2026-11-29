/**
 * Pill discreto con el progreso de los todos del agente y una lista
 * expandible. Solo se monta cuando el flag experimental del workspace está
 * activo y hay una lista publicada por `todowrite`.
 */
import { useId, useState } from "react";
import { todoProgress, type AgentTodo, type TodoStatus } from "../../domain/chat/todos";

const STATUS_LABEL: Record<TodoStatus, string> = {
  pending: "pendiente",
  in_progress: "en curso",
  completed: "hecho",
  cancelled: "cancelado",
};

function ListIcon() {
  return (
    <svg
      width="13"
      height="13"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M9 6h11M9 12h11M9 18h11" />
      <path d="M4 6h.01M4 12h.01M4 18h.01" />
    </svg>
  );
}

type Props = {
  todos: AgentTodo[];
};

export function TodoPill({ todos }: Props) {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const progress = todoProgress(todos);
  if (progress.total === 0) return null;

  const summary = `${progress.completed}/${progress.total}`;
  const detail = [
    `${progress.completed} ${progress.completed === 1 ? "hecho" : "hechos"}`,
    progress.inProgress > 0 ? `${progress.inProgress} en curso` : null,
    progress.pending > 0
      ? `${progress.pending} pendiente${progress.pending === 1 ? "" : "s"}`
      : null,
    progress.cancelled > 0
      ? `${progress.cancelled} cancelado${progress.cancelled === 1 ? "" : "s"}`
      : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className="todo-pill-wrap">
      <button
        type="button"
        className={`todo-pill ${progress.completed === progress.total ? "done" : ""}`}
        aria-expanded={open}
        aria-controls={panelId}
        title={`Todos del agente: ${detail}`}
        onClick={() => setOpen((value) => !value)}
      >
        <ListIcon />
        <span className="todo-pill-key">Todos</span>
        <span className="todo-pill-progress">{summary}</span>
        <span className="todo-pill-detail">{detail}</span>
      </button>
      {open && (
        <div className="todo-panel" id={panelId}>
          <div className="todo-panel-head">
            <span>Todos del agente</span>
            <span className="muted">{summary}</span>
          </div>
          <ul className="todo-list">
            {todos.map((todo, index) => (
              <li key={`${index}-${todo.content}`} className={`todo-item ${todo.status}`}>
                <span className="todo-status" aria-hidden="true" />
                <span className="todo-content">{todo.content}</span>
                <span className="todo-state">{STATUS_LABEL[todo.status]}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
