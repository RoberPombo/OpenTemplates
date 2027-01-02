//! Permisos que pide el agente: modelo del dock y funciones puras para
//! mantenerlo al día con los eventos del servidor, portado de
//! `OpenConfApp/src/domain/chat/permissions.ts`.

use serde_json::Value;

/// Respuesta posible a una petición de permiso (`permission.reply`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    Once,
    Always,
    Reject,
}

/// Origen del permiso: la tool y el mensaje que lo provocaron.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionSource {
    pub kind: String,
    pub message_id: String,
    pub id: String,
}

/// Petición pendiente ya estrechada en la frontera.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionRequest {
    pub id: String,
    pub session_id: String,
    pub action: String,
    pub resources: Vec<String>,
    pub save: Option<Vec<String>>,
    pub message: Option<String>,
    pub metadata: Option<Value>,
    pub source: Option<PermissionSource>,
}

fn action_label(action: &str) -> Option<&'static str> {
    match action {
        "bash" | "shell" => Some("Ejecutar un comando"),
        "read" => Some("Leer un archivo"),
        "edit" => Some("Editar un archivo"),
        "write" => Some("Escribir un archivo"),
        "patch" => Some("Aplicar cambios"),
        "webfetch" => Some("Consultar una URL"),
        "websearch" => Some("Buscar en la web"),
        "external_directory" => Some("Acceder a otra carpeta"),
        "task" => Some("Delegar en un subagente"),
        "skill" => Some("Cargar una skill"),
        "mcp" => Some("Usar un MCP"),
        _ => None,
    }
}

/// Título legible de la acción pedida; cae al identificador si es desconocida.
pub fn permission_title(request: &PermissionRequest) -> String {
    action_label(&request.action)
        .map(str::to_string)
        .unwrap_or_else(|| format!("Permiso para {}", request.action))
}

/// Motivo del agente, sin espacios sobrantes; `None` si no lo dio.
pub fn permission_message(request: &PermissionRequest) -> Option<String> {
    request
        .message
        .as_deref()
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_string)
}

/// Recursos que el agente quiere tocar, sin entradas vacías.
pub fn permission_resources(request: &PermissionRequest) -> Vec<String> {
    request
        .resources
        .iter()
        .map(|resource| resource.trim())
        .filter(|resource| !resource.is_empty())
        .map(str::to_string)
        .collect()
}

/// Nota opcional del rechazo, recortada; `None` si no hay texto útil.
pub fn permission_reply_note(value: &str) -> Option<String> {
    let note = value.trim();
    if note.is_empty() {
        None
    } else {
        Some(note.to_string())
    }
}

/// Añade o reemplaza una petición por su id. El servidor puede reenviar
/// `permission.asked` para una petición ya listada; no debe duplicarse.
pub fn upsert_permission_request(
    requests: &[PermissionRequest],
    request: PermissionRequest,
) -> Vec<PermissionRequest> {
    let mut next = requests.to_vec();
    if let Some(index) = next.iter().position(|item| item.id == request.id) {
        next[index] = request;
    } else {
        next.push(request);
    }
    next
}

/// Quita una petición resuelta; devuelve la misma lista si no estaba.
pub fn remove_permission_request(
    requests: &[PermissionRequest],
    request_id: &str,
) -> Vec<PermissionRequest> {
    if !requests.iter().any(|item| item.id == request_id) {
        return requests.to_vec();
    }
    requests
        .iter()
        .filter(|item| item.id != request_id)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: &str, action: &str, resources: Vec<&str>) -> PermissionRequest {
        PermissionRequest {
            id: id.into(),
            session_id: "s1".into(),
            action: action.into(),
            resources: resources.into_iter().map(str::to_string).collect(),
            save: None,
            message: None,
            metadata: None,
            source: None,
        }
    }

    #[test]
    fn traduce_las_acciones_conocidas() {
        assert_eq!(permission_title(&request("per_1", "bash", vec!["rm -rf dist"])), "Ejecutar un comando");
        assert_eq!(permission_title(&request("per_1", "shell", vec![])), "Ejecutar un comando");
        assert_eq!(permission_title(&request("per_1", "read", vec![])), "Leer un archivo");
        assert_eq!(permission_title(&request("per_1", "edit", vec![])), "Editar un archivo");
        assert_eq!(permission_title(&request("per_1", "write", vec![])), "Escribir un archivo");
        assert_eq!(permission_title(&request("per_1", "patch", vec![])), "Aplicar cambios");
        assert_eq!(permission_title(&request("per_1", "webfetch", vec![])), "Consultar una URL");
        assert_eq!(permission_title(&request("per_1", "websearch", vec![])), "Buscar en la web");
        assert_eq!(
            permission_title(&request("per_1", "external_directory", vec![])),
            "Acceder a otra carpeta"
        );
        assert_eq!(permission_title(&request("per_1", "task", vec![])), "Delegar en un subagente");
        assert_eq!(permission_title(&request("per_1", "skill", vec![])), "Cargar una skill");
        assert_eq!(permission_title(&request("per_1", "mcp", vec![])), "Usar un MCP");
    }

    #[test]
    fn cae_al_identificador_si_la_accion_es_desconocida() {
        assert_eq!(
            permission_title(&request("per_1", "custom_tool", vec![])),
            "Permiso para custom_tool"
        );
    }

    #[test]
    fn limpia_motivo_y_recursos_vacios() {
        let mut req = request("per_1", "bash", vec![]);
        req.message = Some("  hace falta  ".into());
        assert_eq!(permission_message(&req), Some("hace falta".into()));
        req.message = Some("   ".into());
        assert_eq!(permission_message(&req), None);
        req.message = None;
        assert_eq!(permission_message(&req), None);

        let req = request("per_1", "bash", vec!["  git status ", "", "  ", "npm test"]);
        assert_eq!(
            permission_resources(&req),
            vec!["git status".to_string(), "npm test".to_string()]
        );
        let empty = request("per_1", "bash", vec![]);
        assert!(permission_resources(&empty).is_empty());
    }

    #[test]
    fn recorta_la_nota_del_rechazo_y_descarta_la_vacia() {
        assert_eq!(
            permission_reply_note("  mejor usa otro comando  "),
            Some("mejor usa otro comando".into())
        );
        assert_eq!(permission_reply_note("   "), None);
        assert_eq!(permission_reply_note(""), None);
    }

    #[test]
    fn anade_al_final_las_peticiones_nuevas() {
        let first = request("per_1", "bash", vec!["ls"]);
        let second = request("per_2", "read", vec!["README.md"]);
        assert_eq!(
            upsert_permission_request(std::slice::from_ref(&first), second.clone()),
            vec![first, second]
        );
    }

    #[test]
    fn reemplaza_por_id_sin_duplicar_ni_mutar() {
        let original = request("per_1", "bash", vec!["ls"]);
        let mut updated = request("per_1", "bash", vec!["ls"]);
        updated.message = Some("ahora con motivo".into());
        let input = vec![original.clone()];
        let result = upsert_permission_request(&input, updated.clone());
        assert_eq!(result, vec![updated]);
        assert_eq!(input, vec![original]);
    }

    #[test]
    fn quitar_devuelve_igual_si_no_estaba() {
        let input = vec![request("per_1", "bash", vec!["ls"])];
        assert_eq!(remove_permission_request(&input, "per_otro"), input);
        assert!(remove_permission_request(&input, "per_1").is_empty());
    }
}
