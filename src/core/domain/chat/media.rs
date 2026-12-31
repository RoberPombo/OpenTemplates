//! Assets de sesión (`experimental.session.asset`): modelo de la pestaña
//! «Media» del inspector y funciones puras de agrupación, etiquetas y eventos,
//! portado de `OpenConfApp/src/domain/chat/media.ts`. Sin React ni HTTP.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::stream::ChatEvent;
use crate::core::domain::shared::format::{format_bytes, format_duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionAssetType {
    Image,
    Video,
    Audio,
    Document,
}

pub const SESSION_ASSET_TYPES: [SessionAssetType; 4] = [
    SessionAssetType::Image,
    SessionAssetType::Video,
    SessionAssetType::Audio,
    SessionAssetType::Document,
];

impl SessionAssetType {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "image" => Some(Self::Image),
            "video" => Some(Self::Video),
            "audio" => Some(Self::Audio),
            "document" => Some(Self::Document),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Document => "document",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionAssetSource {
    User,
    Tool,
    Generated,
    Reply,
    Written,
}

/// Entrada ya estrechada de `SessionAssetInfo` en la frontera de payloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAsset {
    pub id: String,
    #[serde(rename = "sessionID")]
    pub session_id: String,
    #[serde(rename = "messageID")]
    pub message_id: String,
    pub source: SessionAssetSource,
    #[serde(rename = "type")]
    pub asset_type: SessionAssetType,
    pub mime: String,
    #[serde(default)]
    pub name: Option<String>,
    pub key: String,
    #[serde(rename = "blobID", default)]
    pub blob_id: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub bytes: Option<f64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(rename = "durationMs", default)]
    pub duration_ms: Option<f64>,
    #[serde(default)]
    pub text: Option<String>,
    pub created: i64,
    #[serde(default)]
    pub updated: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionAssetCounts {
    pub image: usize,
    pub video: usize,
    pub audio: usize,
    pub document: usize,
}

/// Página de `experimental.session.asset`; `nextCursor` es `None` si no hay más.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAssetPage {
    pub data: Vec<SessionAsset>,
    pub next_cursor: Option<String>,
    pub counts: Option<SessionAssetCounts>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAssetListInput {
    #[serde(rename = "sessionID")]
    pub session_id: String,
    #[serde(rename = "type", default)]
    pub asset_type: Option<Vec<SessionAssetType>>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub counts: Option<bool>,
    #[serde(default)]
    pub source: Option<SessionAssetSource>,
    #[serde(rename = "messageID", default)]
    pub message_id: Option<String>,
    #[serde(default)]
    pub distinct: Option<bool>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub cursor: Option<String>,
}

pub type SessionAssetFilter = Option<SessionAssetType>;

#[derive(Debug, Clone, PartialEq)]
pub struct SessionAssetGroup {
    pub asset_type: SessionAssetType,
    pub label: String,
    pub items: Vec<SessionAsset>,
}

pub fn is_session_asset_type(value: &str) -> bool {
    SessionAssetType::parse(value).is_some()
}

pub fn asset_type_label(asset_type: SessionAssetType) -> &'static str {
    match asset_type {
        SessionAssetType::Image => "Imágenes",
        SessionAssetType::Video => "Vídeo",
        SessionAssetType::Audio => "Audio",
        SessionAssetType::Document => "Documentos",
    }
}

pub fn empty_asset_counts() -> SessionAssetCounts {
    SessionAssetCounts::default()
}

pub fn summarize_asset_counts(assets: &[SessionAsset]) -> SessionAssetCounts {
    let mut counts = empty_asset_counts();
    for asset in assets {
        match asset.asset_type {
            SessionAssetType::Image => counts.image += 1,
            SessionAssetType::Video => counts.video += 1,
            SessionAssetType::Audio => counts.audio += 1,
            SessionAssetType::Document => counts.document += 1,
        }
    }
    counts
}

pub fn resolve_asset_counts(
    counts: Option<SessionAssetCounts>,
    assets: &[SessionAsset],
) -> SessionAssetCounts {
    counts.unwrap_or_else(|| summarize_asset_counts(assets))
}

pub fn total_asset_counts(counts: &SessionAssetCounts) -> usize {
    counts.image + counts.video + counts.audio + counts.document
}

pub fn asset_matches_filter(asset: &SessionAsset, filter: SessionAssetFilter) -> bool {
    filter.is_none_or(|filter| asset.asset_type == filter)
}

/// Más recientes primero; el id desempata para que el orden sea estable.
pub fn sort_assets_by_recent(assets: &[SessionAsset]) -> Vec<SessionAsset> {
    let mut sorted = assets.to_vec();
    sorted.sort_by(|a, b| {
        b.created
            .cmp(&a.created)
            .then_with(|| a.id.cmp(&b.id))
    });
    sorted
}

pub fn group_session_assets(
    assets: &[SessionAsset],
    filter: SessionAssetFilter,
) -> Vec<SessionAssetGroup> {
    let filtered: Vec<SessionAsset> = assets
        .iter()
        .filter(|asset| asset_matches_filter(asset, filter))
        .cloned()
        .collect();
    let visible = sort_assets_by_recent(&filtered);
    SESSION_ASSET_TYPES
        .into_iter()
        .filter_map(|asset_type| {
            let items: Vec<SessionAsset> = visible
                .iter()
                .filter(|asset| asset.asset_type == asset_type)
                .cloned()
                .collect();
            if items.is_empty() {
                None
            } else {
                Some(SessionAssetGroup {
                    asset_type,
                    label: asset_type_label(asset_type).to_string(),
                    items,
                })
            }
        })
        .collect()
}

fn path_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
        .unwrap_or("")
}

pub fn asset_display_name(asset: &SessionAsset) -> String {
    if let Some(name) = asset
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    let from_path = asset
        .path
        .as_deref()
        .map(path_name)
        .filter(|name| !name.is_empty());
    if let Some(from_path) = from_path {
        return from_path.to_string();
    }
    let prefix: String = asset.id.chars().take(8).collect();
    format!("Asset {prefix}")
}

/// Resumen legible: mime, dimensiones o duración y tamaño.
pub fn asset_meta(asset: &SessionAsset) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !asset.mime.is_empty() {
        parts.push(asset.mime.clone());
    }
    if let (Some(width), Some(height)) = (asset.width, asset.height) {
        parts.push(format!("{width}×{height}"));
    }
    if let Some(duration_ms) = asset.duration_ms
        && duration_ms > 0.0
    {
        parts.push(format_duration(duration_ms));
    }
    if let Some(bytes) = asset.bytes
        && bytes >= 0.0
    {
        parts.push(format_bytes(bytes));
    }
    parts.join(" · ")
}

/// Recorte de una línea para documentos con texto; `None` si no hay texto.
pub fn asset_text_snippet(asset: &SessionAsset, max: usize) -> Option<String> {
    let raw = asset.text.as_deref()?.trim();
    if raw.is_empty() {
        return None;
    }
    let plain: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= max {
        return Some(plain);
    }
    let mut truncated: String = plain.chars().take(max.saturating_sub(1)).collect();
    truncated.truncate(truncated.trim_end().len());
    Some(format!("{truncated}…"))
}

fn asset_event_type(kind: &str) -> bool {
    matches!(
        kind,
        "session.asset.added" | "session.asset.updated" | "session.asset.removed"
    )
}

/// ¿El evento `session.asset.*` invalida la lista de esta sesión?
pub fn event_touches_session_assets(event: &ChatEvent, session_id: Option<&str>) -> bool {
    let Some(session_id) = session_id.filter(|id| !id.is_empty()) else {
        return false;
    };
    if !asset_event_type(&event.kind) {
        return false;
    }
    let Some(data) = event.data.as_object() else {
        return false;
    };
    let direct = data.get("sessionID").and_then(Value::as_str);
    let asset_session = data
        .get("asset")
        .and_then(Value::as_object)
        .and_then(|asset| asset.get("sessionID"))
        .and_then(Value::as_str);
    direct == Some(session_id) || asset_session == Some(session_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asset() -> SessionAsset {
        SessionAsset {
            id: "a1".into(),
            session_id: "s1".into(),
            message_id: "m1".into(),
            source: SessionAssetSource::Tool,
            asset_type: SessionAssetType::Image,
            mime: "image/png".into(),
            name: Some("captura.png".into()),
            key: "k1".into(),
            blob_id: Some("b1".into()),
            path: None,
            bytes: Some(1536.0),
            width: Some(800),
            height: Some(600),
            duration_ms: None,
            text: None,
            created: 100,
            updated: None,
        }
    }

    #[test]
    fn agrupa_por_tipo_en_orden_fijo_y_con_los_mas_recientes_primero() {
        let items = vec![
            SessionAsset {
                id: "doc-old".into(),
                asset_type: SessionAssetType::Document,
                name: Some("notas.md".into()),
                created: 10,
                ..asset()
            },
            SessionAsset {
                id: "img-new".into(),
                name: Some("nueva.png".into()),
                created: 30,
                ..asset()
            },
            SessionAsset {
                id: "img-old".into(),
                name: Some("vieja.png".into()),
                created: 20,
                ..asset()
            },
            SessionAsset {
                id: "audio".into(),
                asset_type: SessionAssetType::Audio,
                name: Some("voz.mp3".into()),
                created: 25,
                ..asset()
            },
        ];
        let groups = group_session_assets(&items, None);
        assert_eq!(
            groups.iter().map(|group| group.asset_type).collect::<Vec<_>>(),
            vec![
                SessionAssetType::Image,
                SessionAssetType::Audio,
                SessionAssetType::Document
            ]
        );
        assert_eq!(groups[0].label, "Imágenes");
        assert_eq!(
            groups[0].items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
            vec!["img-new", "img-old"]
        );
    }

    #[test]
    fn el_filtro_deja_solo_el_tipo_pedido_y_oculta_grupos_vacios() {
        let items = vec![
            asset(),
            SessionAsset {
                id: "d1".into(),
                asset_type: SessionAssetType::Document,
                ..asset()
            },
        ];
        assert_eq!(
            group_session_assets(&items, Some(SessionAssetType::Document))
                .iter()
                .map(|group| group.asset_type)
                .collect::<Vec<_>>(),
            vec![SessionAssetType::Document]
        );
        assert!(group_session_assets(&items, Some(SessionAssetType::Video)).is_empty());
    }

    #[test]
    fn cuenta_por_tipo_y_respeta_los_counts_del_servidor_si_existen() {
        let items = vec![
            asset(),
            SessionAsset {
                id: "a2".into(),
                asset_type: SessionAssetType::Audio,
                ..asset()
            },
        ];
        let derived = summarize_asset_counts(&items);
        assert_eq!(
            derived,
            SessionAssetCounts {
                image: 1,
                video: 0,
                audio: 1,
                document: 0,
            }
        );
        assert_eq!(total_asset_counts(&derived), 2);
        assert_eq!(resolve_asset_counts(Some(derived), &items), derived);
        let server = SessionAssetCounts {
            image: 4,
            video: 1,
            audio: 0,
            document: 2,
        };
        assert_eq!(resolve_asset_counts(Some(server), &items), server);
        assert_eq!(resolve_asset_counts(None, &items), derived);
    }

    #[test]
    fn nombre_resumen_y_texto_legibles() {
        assert_eq!(
            asset_display_name(&SessionAsset {
                name: Some("  captura.png  ".into()),
                ..asset()
            }),
            "captura.png"
        );
        assert_eq!(
            asset_display_name(&SessionAsset {
                name: None,
                path: Some("/tmp/docs/informe.pdf".into()),
                ..asset()
            }),
            "informe.pdf"
        );
        assert_eq!(
            asset_display_name(&SessionAsset {
                id: "abcdef123456".into(),
                name: None,
                path: None,
                ..asset()
            }),
            "Asset abcdef12"
        );
        assert_eq!(asset_meta(&asset()), "image/png · 800×600 · 1.5 KB");
        assert_eq!(
            asset_meta(&SessionAsset {
                asset_type: SessionAssetType::Audio,
                mime: "audio/mpeg".into(),
                width: None,
                height: None,
                bytes: Some(2048.0),
                duration_ms: Some(125_000.0),
                ..asset()
            }),
            "audio/mpeg · 2m 5s · 2.0 KB"
        );
        let long = SessionAsset {
            asset_type: SessionAssetType::Document,
            name: Some("notas.md".into()),
            text: Some(format!("  {}  ", "hola ".repeat(80))),
            ..asset()
        };
        assert!(asset_text_snippet(&long, 20).unwrap().ends_with('…'));
        assert_eq!(
            asset_text_snippet(
                &SessionAsset {
                    text: Some("   ".into()),
                    ..asset()
                },
                240
            ),
            None
        );
    }

    #[test]
    fn recorta_snippet_sin_dejar_espacios_antes_de_la_elipsis() {
        let item = SessionAsset {
            text: Some("uno dos tres cuatro".into()),
            ..asset()
        };
        assert_eq!(asset_text_snippet(&item, 20).as_deref(), Some("uno dos tres cuatro"));
        assert_eq!(asset_text_snippet(&item, 8).as_deref(), Some("uno dos…"));
        assert_eq!(asset_text_snippet(&SessionAsset { text: None, ..asset() }, 20), None);
    }

    #[test]
    fn solo_los_eventos_session_asset_de_la_sesion_activa_piden_refrescar() {
        assert!(event_touches_session_assets(
            &ChatEvent::with_data("session.asset.added", json!({ "sessionID": "s1" })),
            Some("s1")
        ));
        assert!(event_touches_session_assets(
            &ChatEvent::with_data(
                "session.asset.updated",
                json!({ "asset": { "sessionID": "s1" } })
            ),
            Some("s1")
        ));
        assert!(!event_touches_session_assets(
            &ChatEvent::with_data(
                "session.asset.removed",
                json!({ "sessionID": "s2", "assetID": "a1" })
            ),
            Some("s1")
        ));
        assert!(!event_touches_session_assets(
            &ChatEvent::with_data("session.text.delta", json!({ "sessionID": "s1" })),
            Some("s1")
        ));
        assert!(!event_touches_session_assets(
            &ChatEvent::with_data("session.asset.added", json!({ "sessionID": "s1" })),
            None
        ));
    }

    #[test]
    fn valida_tipos_de_asset_y_etiquetas() {
        assert!(is_session_asset_type("image"));
        assert!(is_session_asset_type("document"));
        assert!(!is_session_asset_type("text"));
        assert_eq!(asset_type_label(SessionAssetType::Video), "Vídeo");
        assert_eq!(asset_type_label(SessionAssetType::Document), "Documentos");
        assert!(asset_matches_filter(&asset(), None));
        assert!(asset_matches_filter(
            &asset(),
            Some(SessionAssetType::Image)
        ));
        assert!(!asset_matches_filter(
            &asset(),
            Some(SessionAssetType::Audio)
        ));
    }
}
