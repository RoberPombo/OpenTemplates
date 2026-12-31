//! Tipos y parseo de los todos del agente (`todowrite`), portados de
//! `OpenConfApp/src/domain/chat/agentTodos.ts`.
//!
//! Módulo neutral sin dependencias de `messages` para que el grafo de chat no
//! tenga ciclos.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
    Cancelled,
}

impl TodoStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTodo {
    pub content: String,
    pub status: TodoStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoProgress {
    pub total: usize,
    pub completed: usize,
    pub pending: usize,
    pub in_progress: usize,
    pub cancelled: usize,
}

/// Convierte la entrada de `todowrite` en una lista tipada. Devuelve `None` si
/// no hay `todos` o no es un array; las filas sin contenido se descartan y un
/// estado desconocido se trata como `pending`, igual que el cliente oficial.
pub fn to_agent_todos(input: Option<&Value>) -> Option<Vec<AgentTodo>> {
    let todos = input?.as_object()?.get("todos")?.as_array()?;
    let mut result = Vec::new();
    for item in todos {
        let Some(todo) = item.as_object() else {
            continue;
        };
        let content = todo
            .get("content")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if content.is_empty() {
            continue;
        }
        let status = todo
            .get("status")
            .and_then(Value::as_str)
            .and_then(TodoStatus::parse)
            .unwrap_or(TodoStatus::Pending);
        result.push(AgentTodo {
            content: content.to_string(),
            status,
        });
    }
    Some(result)
}

pub fn todo_progress(todos: &[AgentTodo]) -> TodoProgress {
    let mut progress = TodoProgress {
        total: todos.len(),
        ..Default::default()
    };
    for todo in todos {
        match todo.status {
            TodoStatus::Completed => progress.completed += 1,
            TodoStatus::InProgress => progress.in_progress += 1,
            TodoStatus::Cancelled => progress.cancelled += 1,
            TodoStatus::Pending => progress.pending += 1,
        }
    }
    progress
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn todo(content: &str, status: TodoStatus) -> AgentTodo {
        AgentTodo {
            content: content.to_string(),
            status,
        }
    }

    #[test]
    fn parsea_contenido_y_estado_validos() {
        let input = json!({
            "todos": [
                { "content": "Leer", "status": "completed" },
                { "content": "Escribir", "status": "in_progress" },
                { "content": "Probar", "status": "pending" },
                { "content": "Descartar", "status": "cancelled" }
            ]
        });
        assert_eq!(
            to_agent_todos(Some(&input)),
            Some(vec![
                todo("Leer", TodoStatus::Completed),
                todo("Escribir", TodoStatus::InProgress),
                todo("Probar", TodoStatus::Pending),
                todo("Descartar", TodoStatus::Cancelled),
            ])
        );
    }

    #[test]
    fn una_lista_vacia_se_conserva_como_lista_vacia() {
        let input = json!({ "todos": [] });
        assert_eq!(to_agent_todos(Some(&input)), Some(vec![]));
    }

    #[test]
    fn sin_todos_o_con_forma_invalida_devuelve_none() {
        assert_eq!(to_agent_todos(None), None);
        assert_eq!(to_agent_todos(Some(&json!({}))), None);
        assert_eq!(to_agent_todos(Some(&json!({ "todos": "x" }))), None);
        assert_eq!(to_agent_todos(Some(&json!(null))), None);
        assert_eq!(to_agent_todos(Some(&json!([]))), None);
    }

    #[test]
    fn descarta_filas_sin_contenido_y_normaliza_estados_desconocidos() {
        let input = json!({
            "todos": [
                { "content": "  ", "status": "completed" },
                { "content": "Válida", "status": "otro" },
                42
            ]
        });
        assert_eq!(
            to_agent_todos(Some(&input)),
            Some(vec![todo("Válida", TodoStatus::Pending)])
        );
    }

    #[test]
    fn recorta_espacios_del_contenido() {
        let input = json!({ "todos": [{ "content": "  Leer  ", "status": "completed" }] });
        assert_eq!(
            to_agent_todos(Some(&input)),
            Some(vec![todo("Leer", TodoStatus::Completed)])
        );
    }

    #[test]
    fn cuenta_cada_estado() {
        let todos = vec![
            todo("a", TodoStatus::Completed),
            todo("b", TodoStatus::Completed),
            todo("c", TodoStatus::InProgress),
            todo("d", TodoStatus::Pending),
            todo("e", TodoStatus::Cancelled),
        ];
        assert_eq!(
            todo_progress(&todos),
            TodoProgress {
                total: 5,
                completed: 2,
                in_progress: 1,
                pending: 1,
                cancelled: 1,
            }
        );
    }

    #[test]
    fn lista_vacia() {
        assert_eq!(
            todo_progress(&[]),
            TodoProgress {
                total: 0,
                completed: 0,
                in_progress: 0,
                pending: 0,
                cancelled: 0,
            }
        );
    }
}
