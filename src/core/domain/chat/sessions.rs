//! Lista de sesiones de un workspace: modelo de la UI y funciones puras de
//! orden, búsqueda y detección de eventos que la invalidan, portado de
//! `OpenConfApp/src/domain/chat/sessions.ts`. Sin React ni HTTP.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Clave de metadata con la instantánea del perfil que creó la sesión.
pub const SESSION_PROFILE_METADATA_KEY: &str = "opentemplates.profile";

pub const UNTITLED_SESSION: &str = "Sesión sin título";

/// Perfil con el que se creó una sesión; `model` puede ser nulo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionProfile {
    pub id: String,
    pub name: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTokens {
    pub input: u64,
    pub output: u64,
}

/// Sesión tal como la consume el panel: título ya resuelto y uso acumulado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub created: i64,
    pub updated: i64,
    pub cost: f64,
    pub tokens: SessionTokens,
    /// Archivada en el servidor: solo aparece en el modo «Archivadas».
    pub archived: bool,
    /// Perfil que creó la sesión; `None` en sesiones antiguas o sin dato.
    pub profile: Option<SessionProfile>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSessionTokenUsage {
    #[serde(default)]
    pub input: Option<u64>,
    #[serde(default)]
    pub output: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSessionTime {
    #[serde(default)]
    pub created: Option<i64>,
    #[serde(default)]
    pub updated: Option<i64>,
    #[serde(default)]
    pub archived: Option<i64>,
}

/// Payload del servidor ya estrechado en la frontera (`data/opencodePayloads`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RawSessionSummary {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub cost: Option<f64>,
    #[serde(default)]
    pub tokens: Option<RawSessionTokenUsage>,
    #[serde(default)]
    pub time: Option<RawSessionTime>,
    /// Algunos servidores marcan el archivado en nivel superior.
    #[serde(default)]
    pub archived: Option<bool>,
    /// Metadata opaca de la sesión; el perfil se lee de aquí.
    #[serde(default)]
    pub metadata: Option<Value>,
}

/// Instantánea del perfil para guardar en la metadata de la sesión.
pub fn session_profile(id: &str, name: &str, model: Option<&str>) -> Option<SessionProfile> {
    let id = id.trim();
    let name = name.trim();
    if id.is_empty() || name.is_empty() {
        return None;
    }
    let model = model
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string);
    Some(SessionProfile {
        id: id.to_string(),
        name: name.to_string(),
        model,
    })
}

/// Metadata que se pasa a `session.create`; `None` si no hay perfil.
pub fn profile_metadata(profile: Option<&SessionProfile>) -> Option<Value> {
    let profile = profile?;
    let inner = serde_json::json!({
        "id": profile.id,
        "name": profile.name,
        "model": profile.model,
    });
    let mut metadata = Map::new();
    metadata.insert(SESSION_PROFILE_METADATA_KEY.to_string(), inner);
    Some(Value::Object(metadata))
}

/// Lee la instantánea del perfil de la metadata opaca de una sesión.
pub fn read_session_profile(metadata: &Value) -> Option<SessionProfile> {
    let record = metadata
        .as_object()?
        .get(SESSION_PROFILE_METADATA_KEY)?
        .as_object()?;
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let name = record
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if id.is_empty() || name.is_empty() {
        return None;
    }
    let model = record
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string);
    Some(SessionProfile {
        id: id.to_string(),
        name: name.to_string(),
        model,
    })
}

pub fn to_session_summaries(raw: &[RawSessionSummary]) -> Vec<SessionSummary> {
    raw.iter()
        .map(|item| {
            let created = item.time.as_ref().and_then(|time| time.created).unwrap_or(0);
            let updated = item
                .time
                .as_ref()
                .and_then(|time| time.updated)
                .or_else(|| item.time.as_ref().and_then(|time| time.created))
                .unwrap_or(0);
            let title = item
                .title
                .as_deref()
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .unwrap_or(UNTITLED_SESSION)
                .to_string();
            let archived = item.archived == Some(true)
                || item
                    .time
                    .as_ref()
                    .is_some_and(|time| time.archived.is_some());
            SessionSummary {
                id: item.id.clone(),
                title,
                created,
                updated,
                cost: item.cost.unwrap_or(0.0),
                tokens: SessionTokens {
                    input: item
                        .tokens
                        .as_ref()
                        .and_then(|tokens| tokens.input)
                        .unwrap_or(0),
                    output: item
                        .tokens
                        .as_ref()
                        .and_then(|tokens| tokens.output)
                        .unwrap_or(0),
                },
                archived,
                profile: item
                    .metadata
                    .as_ref()
                    .and_then(read_session_profile),
            }
        })
        .collect()
}

/// Más reciente primero; las sesiones sin fecha quedan al final.
pub fn sort_sessions_by_recent(sessions: &[SessionSummary]) -> Vec<SessionSummary> {
    let mut sorted = sessions.to_vec();
    sorted.sort_by_key(|session| std::cmp::Reverse(session.updated));
    sorted
}

/// Filtro por título, sin distinguir mayúsculas ni espacios sobrantes.
pub fn filter_sessions(sessions: &[SessionSummary], query: &str) -> Vec<SessionSummary> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return sessions.to_vec();
    }
    sessions
        .iter()
        .filter(|session| session.title.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// Eventos del servidor que pueden cambiar la lista (alta, baja, título,
/// archivado o uso).
pub fn event_touches_session_list(event_type: &str) -> bool {
    matches!(
        event_type,
        "session.created"
            | "session.deleted"
            | "session.renamed"
            | "session.moved"
            | "session.forked"
            | "session.archived"
            | "session.unarchived"
            | "session.metadata.updated"
            | "session.idle"
            | "session.execution.succeeded"
            | "session.execution.failed"
            | "session.execution.interrupted"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn raw(value: Value) -> RawSessionSummary {
        serde_json::from_value(value).unwrap()
    }

    fn summary(id: &str, title: &str, updated: i64) -> SessionSummary {
        SessionSummary {
            id: id.into(),
            title: title.into(),
            created: 1,
            updated,
            cost: 0.0,
            tokens: SessionTokens::default(),
            archived: false,
            profile: None,
        }
    }

    #[test]
    fn to_session_summaries_resuelve_titulo_fechas_coste_y_tokens() {
        let sessions = to_session_summaries(&[raw(json!({
            "id": "s1",
            "title": "  Arreglar login  ",
            "cost": 0.42,
            "tokens": { "input": 10, "output": 20 },
            "time": { "created": 100, "updated": 200 }
        }))]);
        assert_eq!(
            sessions,
            vec![SessionSummary {
                id: "s1".into(),
                title: "Arreglar login".into(),
                created: 100,
                updated: 200,
                cost: 0.42,
                tokens: SessionTokens { input: 10, output: 20 },
                archived: false,
                profile: None,
            }]
        );
    }

    #[test]
    fn to_session_summaries_rellena_huecos_sin_romper_la_fila() {
        let sessions = to_session_summaries(&[raw(json!({ "id": "s1", "title": "   " }))]);
        assert_eq!(
            sessions[0],
            SessionSummary {
                id: "s1".into(),
                title: UNTITLED_SESSION.into(),
                created: 0,
                updated: 0,
                cost: 0.0,
                tokens: SessionTokens { input: 0, output: 0 },
                archived: false,
                profile: None,
            }
        );
    }

    #[test]
    fn to_session_summaries_usa_created_como_updated_si_falta() {
        let sessions =
            to_session_summaries(&[raw(json!({ "id": "s1", "time": { "created": 50 } }))]);
        assert_eq!(sessions[0].updated, 50);
    }

    #[test]
    fn to_session_summaries_marca_archivada_por_time_archived_o_archived() {
        let by_time = to_session_summaries(&[raw(json!({
            "id": "s1",
            "time": { "created": 1, "updated": 1, "archived": 9 }
        }))]);
        assert!(by_time[0].archived);
        let by_flag =
            to_session_summaries(&[raw(json!({ "id": "s1", "archived": true }))]);
        assert!(by_flag[0].archived);
        let active = to_session_summaries(&[raw(json!({ "id": "s1" }))]);
        assert!(!active[0].archived);
    }

    #[test]
    fn to_session_summaries_lee_el_perfil_y_tolera_datos_invalidos() {
        let profile = json!({ "id": "backend", "name": "Backend", "model": "openai/gpt" });
        let with_profile = to_session_summaries(&[raw(json!({
            "id": "s1",
            "metadata": { "opentemplates.profile": profile }
        }))]);
        assert_eq!(
            with_profile[0].profile,
            Some(SessionProfile {
                id: "backend".into(),
                name: "Backend".into(),
                model: Some("openai/gpt".into()),
            })
        );
        let bare = to_session_summaries(&[raw(json!({ "id": "s1" }))]);
        assert_eq!(bare[0].profile, None);
        let invalid = to_session_summaries(&[raw(json!({
            "id": "s1",
            "metadata": { "opentemplates.profile": { "id": "", "name": "" } }
        }))]);
        assert_eq!(invalid[0].profile, None);
        let non_string_model = to_session_summaries(&[raw(json!({
            "id": "s1",
            "metadata": { "opentemplates.profile": { "id": "x", "name": "X", "model": 3 } }
        }))]);
        assert_eq!(
            non_string_model[0].profile,
            Some(SessionProfile {
                id: "x".into(),
                name: "X".into(),
                model: None,
            })
        );
    }

    #[test]
    fn session_profile_recorta_y_descarta_vacios() {
        assert_eq!(session_profile("  ", "Backend", None), None);
        assert_eq!(session_profile("backend", "  ", None), None);
        assert_eq!(
            session_profile(" backend ", " Backend ", Some("  openai/gpt  ")),
            Some(SessionProfile {
                id: "backend".into(),
                name: "Backend".into(),
                model: Some("openai/gpt".into()),
            })
        );
        assert_eq!(
            session_profile("backend", "Backend", Some("   ")),
            Some(SessionProfile {
                id: "backend".into(),
                name: "Backend".into(),
                model: None,
            })
        );
    }

    #[test]
    fn metadata_del_perfil_se_construye_y_se_vuelve_a_leer() {
        assert_eq!(profile_metadata(None), None);
        let profile = SessionProfile {
            id: "backend".into(),
            name: "Backend".into(),
            model: None,
        };
        let metadata = profile_metadata(Some(&profile)).unwrap();
        assert_eq!(
            metadata,
            json!({
                "opentemplates.profile": { "id": "backend", "name": "Backend", "model": null }
            })
        );
        assert_eq!(read_session_profile(&metadata), Some(profile));
        assert_eq!(read_session_profile(&json!("nada")), None);
    }

    #[test]
    fn ordena_por_actividad_reciente_sin_mutar_la_entrada() {
        let sessions = vec![
            summary("a", "Refactor de login", 10),
            summary("b", "Migración de tests", 30),
            summary("c", "Sin fecha", 0),
        ];
        let sorted = sort_sessions_by_recent(&sessions);
        assert_eq!(
            sorted.iter().map(|session| session.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a", "c"]
        );
        assert_eq!(
            sessions.iter().map(|session| session.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
    }

    #[test]
    fn filtra_por_titulo_sin_mayusculas_y_tolera_espacios() {
        let sessions = vec![
            summary("a", "Refactor de login", 10),
            summary("b", "Migración de tests", 30),
            summary("c", "Sin fecha", 0),
        ];
        assert_eq!(
            filter_sessions(&sessions, "  LOGIN ")
                .iter()
                .map(|session| session.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a"]
        );
        assert_eq!(
            filter_sessions(&sessions, "")
                .iter()
                .map(|session| session.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
        assert!(filter_sessions(&sessions, "nada").is_empty());
    }

    #[test]
    fn reconoce_altas_bajas_renombrados_y_fin_de_turno() {
        for event in [
            "session.created",
            "session.deleted",
            "session.renamed",
            "session.archived",
            "session.unarchived",
            "session.idle",
            "session.execution.failed",
            "session.metadata.updated",
        ] {
            assert!(event_touches_session_list(event), "{event}");
        }
        assert!(!event_touches_session_list("session.text.delta"));
    }
}
