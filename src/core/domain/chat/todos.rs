//! Todos del agente: lectura de la última lista publicada en el historial,
//! portado de `OpenConfApp/src/domain/chat/todos.ts`.

use super::messages::{ChatMessage, ChatRole, ToolStatus};

pub use super::agent_todos::{AgentTodo, TodoProgress, TodoStatus, to_agent_todos, todo_progress};

/// Última lista publicada por `todowrite` en el historial visible.
pub fn latest_todo_list(messages: &[ChatMessage]) -> Option<Vec<AgentTodo>> {
    for message in messages.iter().rev() {
        if message.role != ChatRole::Assistant {
            continue;
        }
        for tool in message.tools.iter().rev() {
            if tool.name != "todowrite" || tool.status != ToolStatus::Completed {
                continue;
            }
            // La última llamada completada manda: si su entrada no es válida no
            // se reutiliza una lista anterior.
            return tool.todos.clone().flatten();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::chat::messages::ToolActivity;

    fn todo(content: &str) -> AgentTodo {
        AgentTodo {
            content: content.into(),
            status: TodoStatus::Pending,
        }
    }

    fn tool(id: &str, name: &str, status: ToolStatus, todos: Option<Option<Vec<AgentTodo>>>) -> ToolActivity {
        ToolActivity {
            id: id.into(),
            name: name.into(),
            status,
            detail: String::new(),
            todos,
            code: None,
            result: None,
            calls: None,
            truncated: None,
        }
    }

    fn todowrite(id: &str, todos: Option<Option<Vec<AgentTodo>>>) -> ToolActivity {
        tool(id, "todowrite", ToolStatus::Completed, todos)
    }

    fn message(id: &str, tools: Vec<ToolActivity>, role: ChatRole) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role,
            text: String::new(),
            reasoning: String::new(),
            tools,
            model: None,
            agent: None,
            created: 0,
            completed: None,
        }
    }

    #[test]
    fn toma_la_ultima_llamada_completada_aunque_haya_otras_herramientas() {
        let messages = vec![
            message(
                "m1",
                vec![todowrite("a", Some(Some(vec![todo("viejo")])))],
                ChatRole::Assistant,
            ),
            message(
                "m2",
                vec![
                    todowrite("b", Some(Some(vec![todo("nuevo")]))),
                    tool("c", "bash", ToolStatus::Completed, None),
                ],
                ChatRole::Assistant,
            ),
        ];
        assert_eq!(latest_todo_list(&messages), Some(vec![todo("nuevo")]));
    }

    #[test]
    fn ignora_herramientas_que_no_son_todowrite_y_no_completadas() {
        let messages = vec![
            message(
                "m1",
                vec![tool("a", "bash", ToolStatus::Completed, Some(Some(vec![todo("no")])))],
                ChatRole::Assistant,
            ),
            message(
                "m2",
                vec![tool(
                    "b",
                    "todowrite",
                    ToolStatus::Running,
                    Some(Some(vec![todo("tampoco")])),
                )],
                ChatRole::Assistant,
            ),
        ];
        assert_eq!(latest_todo_list(&messages), None);
    }

    #[test]
    fn una_lista_vacia_limpia_los_todos_anteriores() {
        let messages = vec![
            message(
                "m1",
                vec![todowrite("a", Some(Some(vec![todo("viejo")])))],
                ChatRole::Assistant,
            ),
            message("m2", vec![todowrite("b", Some(Some(vec![])))], ChatRole::Assistant),
        ];
        assert_eq!(latest_todo_list(&messages), Some(vec![]));
    }

    #[test]
    fn una_ultima_entrada_invalida_no_reutiliza_la_anterior() {
        let messages = vec![
            message(
                "m1",
                vec![todowrite("a", Some(Some(vec![todo("viejo")])))],
                ChatRole::Assistant,
            ),
            message("m2", vec![todowrite("b", Some(None))], ChatRole::Assistant),
        ];
        assert_eq!(latest_todo_list(&messages), None);
        // Campo ausente también cuenta como inválido.
        let messages = vec![
            message(
                "m1",
                vec![todowrite("a", Some(Some(vec![todo("viejo")])))],
                ChatRole::Assistant,
            ),
            message("m2", vec![todowrite("b", None)], ChatRole::Assistant),
        ];
        assert_eq!(latest_todo_list(&messages), None);
    }

    #[test]
    fn solo_mira_mensajes_de_asistente() {
        let messages = vec![message(
            "u1",
            vec![todowrite("a", Some(Some(vec![todo("usuario")])))],
            ChatRole::User,
        )];
        assert_eq!(latest_todo_list(&messages), None);
        assert_eq!(latest_todo_list(&[]), None);
    }
}
