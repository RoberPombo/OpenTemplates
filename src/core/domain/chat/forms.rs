//! Preguntas del agente mediante formularios (`session.form`), portado de
//! `OpenConfApp/src/domain/chat/forms.ts`.
//!
//! Modelo del dock y funciones puras de valores por defecto, visibilidad y
//! validación. Sin React ni HTTP.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FormValue {
    String(String),
    Number(f64),
    Bool(bool),
    Strings(Vec<String>),
}

impl FormValue {
    fn as_array_contains(&self, expected: &str) -> Option<bool> {
        match self {
            FormValue::Strings(values) => Some(values.iter().any(|value| value == expected)),
            _ => None,
        }
    }
}

/// Respuesta de un formulario: una entrada por `key` de campo.
pub type FormAnswer = BTreeMap<String, FormValue>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormWhenOp {
    Eq,
    Neq,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormConditionValue {
    String(String),
    Number(f64),
    Bool(bool),
}

impl FormConditionValue {
    fn as_string(&self) -> String {
        match self {
            FormConditionValue::String(value) => value.clone(),
            FormConditionValue::Number(value) => value.to_string(),
            FormConditionValue::Bool(value) => value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormWhen {
    pub key: String,
    pub op: FormWhenOp,
    pub value: FormConditionValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormOption {
    pub value: String,
    pub label: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormFieldKind {
    String {
        format: Option<String>,
        min_length: Option<usize>,
        max_length: Option<usize>,
        pattern: Option<String>,
        placeholder: Option<String>,
        options: Vec<FormOption>,
        default: Option<String>,
        custom: bool,
    },
    Number {
        integer: bool,
        minimum: Option<f64>,
        maximum: Option<f64>,
        default: Option<f64>,
    },
    Boolean {
        default: Option<bool>,
    },
    Multiselect {
        options: Vec<FormOption>,
        min_items: Option<usize>,
        max_items: Option<usize>,
        default: Option<Vec<String>>,
        custom: bool,
    },
    External {
        url: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormField {
    pub key: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub required: bool,
    pub hidden: bool,
    pub when: Vec<FormWhen>,
    pub kind: FormFieldKind,
}

/// Formulario pendiente ya estrechado en la frontera.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentForm {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub metadata: Option<Value>,
    pub fields: Vec<FormField>,
}

/// Título legible del campo; cae a su clave si no trae `title`.
pub fn form_field_label(field: &FormField) -> String {
    field
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(&field.key)
        .to_string()
}

fn scalar_matches(value: &FormValue, condition: &FormConditionValue) -> bool {
    match (value, condition) {
        (FormValue::String(value), FormConditionValue::String(condition)) => value == condition,
        (FormValue::Number(value), FormConditionValue::Number(condition)) => value == condition,
        (FormValue::Bool(value), FormConditionValue::Bool(condition)) => value == condition,
        _ => false,
    }
}

fn condition_holds(condition: &FormWhen, answer: &FormAnswer) -> bool {
    let value = answer.get(&condition.key);
    let equal = match value {
        Some(value) => match value.as_array_contains(&condition.value.as_string()) {
            Some(included) => included,
            None => scalar_matches(value, &condition.value),
        },
        None => false,
    };
    match condition.op {
        FormWhenOp::Eq => equal,
        FormWhenOp::Neq => !equal,
    }
}

/// Un campo se pinta si no está oculto y sus condiciones se cumplen.
pub fn is_form_field_visible(field: &FormField, answer: &FormAnswer) -> bool {
    if field.hidden {
        return false;
    }
    field
        .when
        .iter()
        .all(|condition| condition_holds(condition, answer))
}

pub fn visible_form_fields<'a>(form: &'a AgentForm, answer: &FormAnswer) -> Vec<&'a FormField> {
    form.fields
        .iter()
        .filter(|field| is_form_field_visible(field, answer))
        .collect()
}

/// Valores iniciales declarados por el servidor (solo campos visibles).
pub fn default_form_answer(form: &AgentForm) -> FormAnswer {
    let mut answer = FormAnswer::new();
    for field in &form.fields {
        if field.hidden || matches!(field.kind, FormFieldKind::External { .. }) {
            continue;
        }
        let value = match &field.kind {
            FormFieldKind::String { default: Some(value), .. } => {
                Some(FormValue::String(value.clone()))
            }
            FormFieldKind::Number { default: Some(value), .. } => {
                Some(FormValue::Number(*value))
            }
            FormFieldKind::Boolean { default: Some(value) } => Some(FormValue::Bool(*value)),
            FormFieldKind::Multiselect { default: Some(values), .. } => {
                Some(FormValue::Strings(values.clone()))
            }
            _ => None,
        };
        if let Some(value) = value {
            answer.insert(field.key.clone(), value);
        }
    }
    answer
}

fn has_value(field: &FormField, value: Option<&FormValue>) -> bool {
    let Some(value) = value else {
        return false;
    };
    match &field.kind {
        FormFieldKind::String { .. } => {
            matches!(value, FormValue::String(text) if !text.trim().is_empty())
        }
        FormFieldKind::Number { .. } => {
            matches!(value, FormValue::Number(number) if number.is_finite())
        }
        FormFieldKind::Boolean { .. } => matches!(value, FormValue::Bool(_)),
        FormFieldKind::Multiselect { min_items, .. } => {
            let FormValue::Strings(values) = value else {
                return false;
            };
            let minimum = min_items.unwrap_or(if field.required { 1 } else { 0 });
            values.len() >= minimum
        }
        FormFieldKind::External { .. } => true,
    }
}

/// ¿Están cubiertos todos los campos obligatorios visibles?
pub fn is_form_answer_complete(form: &AgentForm, answer: &FormAnswer) -> bool {
    visible_form_fields(form, answer)
        .into_iter()
        .all(|field| !field.required || has_value(field, answer.get(&field.key)))
}

/// Añade o reemplaza un formulario por su id.
pub fn upsert_agent_form(forms: &[AgentForm], form: AgentForm) -> Vec<AgentForm> {
    let mut next = forms.to_vec();
    if let Some(index) = next.iter().position(|item| item.id == form.id) {
        next[index] = form;
    } else {
        next.push(form);
    }
    next
}

/// Quita un formulario resuelto (respondido o cancelado).
pub fn remove_agent_form(forms: &[AgentForm], form_id: &str) -> Vec<AgentForm> {
    if !forms.iter().any(|item| item.id == form_id) {
        return forms.to_vec();
    }
    forms
        .iter()
        .filter(|item| item.id != form_id)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_field(key: &str, title: Option<&str>) -> FormField {
        FormField {
            key: key.into(),
            title: title.map(str::to_string),
            description: None,
            required: false,
            hidden: false,
            when: Vec::new(),
            kind: FormFieldKind::String {
                format: None,
                min_length: None,
                max_length: None,
                pattern: None,
                placeholder: None,
                options: Vec::new(),
                default: None,
                custom: false,
            },
        }
    }

    fn form_with(fields: Vec<FormField>) -> AgentForm {
        AgentForm {
            id: "frm_1".into(),
            session_id: "s1".into(),
            title: "¿Qué hago?".into(),
            metadata: None,
            fields,
        }
    }

    fn answer(entries: &[(&str, FormValue)]) -> FormAnswer {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect()
    }

    fn keys(fields: Vec<&FormField>) -> Vec<String> {
        fields.into_iter().map(|field| field.key.clone()).collect()
    }

    #[test]
    fn default_copia_string_bool_y_lista() {
        let modo = FormField {
            kind: FormFieldKind::String {
                format: None,
                min_length: None,
                max_length: None,
                pattern: None,
                placeholder: None,
                options: Vec::new(),
                default: Some("dev".into()),
                custom: false,
            },
            ..string_field("modo", None)
        };
        let tests = FormField {
            kind: FormFieldKind::Boolean { default: Some(false) },
            ..string_field("tests", None)
        };
        let incluir = FormField {
            kind: FormFieldKind::Multiselect {
                options: Vec::new(),
                min_items: None,
                max_items: None,
                default: Some(vec!["a".into()]),
                custom: false,
            },
            ..string_field("incluir", None)
        };
        let result = default_form_answer(&form_with(vec![modo, tests, incluir]));
        assert_eq!(
            result,
            answer(&[
                ("modo", FormValue::String("dev".into())),
                ("tests", FormValue::Bool(false)),
                ("incluir", FormValue::Strings(vec!["a".into()])),
            ])
        );
    }

    #[test]
    fn default_ignora_campos_ocultos_y_externos() {
        let mut hidden = string_field("oculto", None);
        hidden.hidden = true;
        hidden.kind = FormFieldKind::String {
            format: None,
            min_length: None,
            max_length: None,
            pattern: None,
            placeholder: None,
            options: Vec::new(),
            default: Some("x".into()),
            custom: false,
        };
        let external = FormField {
            kind: FormFieldKind::External { url: "https://example.com".into() },
            ..string_field("url", None)
        };
        assert!(default_form_answer(&form_with(vec![hidden, external])).is_empty());
    }

    #[test]
    fn visible_respeta_hidden_y_condiciones_when() {
        let mut entorno = string_field("entorno", None);
        entorno.kind = FormFieldKind::String {
            format: None,
            min_length: None,
            max_length: None,
            pattern: None,
            placeholder: None,
            options: Vec::new(),
            default: Some("dev".into()),
            custom: false,
        };
        let prod = FormField {
            when: vec![FormWhen {
                key: "entorno".into(),
                op: FormWhenOp::Eq,
                value: FormConditionValue::String("prod".into()),
            }],
            ..string_field("prod", None)
        };
        let mut oculto = string_field("oculto", None);
        oculto.hidden = true;
        let target = form_with(vec![entorno, prod, oculto]);

        assert_eq!(
            keys(visible_form_fields(&target, &answer(&[("entorno", FormValue::String("dev".into()))]))),
            vec!["entorno"]
        );
        assert_eq!(
            keys(visible_form_fields(&target, &answer(&[("entorno", FormValue::String("prod".into()))]))),
            vec!["entorno", "prod"]
        );
    }

    #[test]
    fn visible_soporta_neq_y_listas_en_condiciones() {
        let field = FormField {
            when: vec![
                FormWhen {
                    key: "entorno".into(),
                    op: FormWhenOp::Neq,
                    value: FormConditionValue::String("prod".into()),
                },
                FormWhen {
                    key: "tags".into(),
                    op: FormWhenOp::Eq,
                    value: FormConditionValue::String("a".into()),
                },
            ],
            ..string_field("extra", None)
        };
        assert!(is_form_field_visible(
            &field,
            &answer(&[
                ("entorno", FormValue::String("dev".into())),
                ("tags", FormValue::Strings(vec!["a".into(), "b".into()])),
            ])
        ));
        assert!(!is_form_field_visible(
            &field,
            &answer(&[
                ("entorno", FormValue::String("prod".into())),
                ("tags", FormValue::Strings(vec!["a".into()])),
            ])
        ));
        assert!(!is_form_field_visible(&field, &answer(&[])));
    }

    #[test]
    fn etiqueta_usa_title_y_cae_a_key() {
        assert_eq!(form_field_label(&string_field("notas", Some("  Notas "))), "Notas");
        assert_eq!(form_field_label(&string_field("notas", None)), "notas");
        assert_eq!(form_field_label(&string_field("notas", Some("   "))), "notas");
    }

    #[test]
    fn exige_campos_obligatorios_visibles() {
        let mut entorno = string_field("entorno", Some("Entorno"));
        entorno.required = true;
        let target = form_with(vec![entorno, string_field("notas", Some("Notas"))]);
        assert!(!is_form_answer_complete(&target, &answer(&[])));
        assert!(!is_form_answer_complete(
            &target,
            &answer(&[("entorno", FormValue::String("  ".into()))])
        ));
        assert!(is_form_answer_complete(
            &target,
            &answer(&[("entorno", FormValue::String("dev".into()))])
        ));
    }

    #[test]
    fn valida_numeros_y_multiseleccion_y_booleans() {
        let mut puerto = string_field("puerto", None);
        puerto.required = true;
        puerto.kind = FormFieldKind::Number {
            integer: true,
            minimum: None,
            maximum: None,
            default: None,
        };
        let mut incluir = string_field("incluir", None);
        incluir.required = true;
        incluir.kind = FormFieldKind::Multiselect {
            options: Vec::new(),
            min_items: Some(2),
            max_items: None,
            default: None,
            custom: false,
        };
        let mut acepto = string_field("acepto", None);
        acepto.required = true;
        acepto.kind = FormFieldKind::Boolean { default: None };
        let target = form_with(vec![puerto, incluir, acepto]);

        assert!(!is_form_answer_complete(
            &target,
            &answer(&[
                ("puerto", FormValue::Number(3000.0)),
                ("incluir", FormValue::Strings(vec!["a".into()])),
                ("acepto", FormValue::Bool(true)),
            ])
        ));
        assert!(is_form_answer_complete(
            &target,
            &answer(&[
                ("puerto", FormValue::Number(3000.0)),
                ("incluir", FormValue::Strings(vec!["a".into(), "b".into()])),
                ("acepto", FormValue::Bool(true)),
            ])
        ));
        assert!(!is_form_answer_complete(
            &target,
            &answer(&[
                ("puerto", FormValue::Number(f64::NAN)),
                ("incluir", FormValue::Strings(vec!["a".into(), "b".into()])),
                ("acepto", FormValue::Bool(true)),
            ])
        ));
    }

    #[test]
    fn campo_condicionado_oculto_no_bloquea() {
        let mut entorno = string_field("entorno", None);
        entorno.required = true;
        entorno.kind = FormFieldKind::String {
            format: None,
            min_length: None,
            max_length: None,
            pattern: None,
            placeholder: None,
            options: Vec::new(),
            default: Some("dev".into()),
            custom: false,
        };
        let mut prod = string_field("prod", None);
        prod.required = true;
        prod.when = vec![FormWhen {
            key: "entorno".into(),
            op: FormWhenOp::Eq,
            value: FormConditionValue::String("prod".into()),
        }];
        let target = form_with(vec![entorno, prod]);
        assert!(is_form_answer_complete(
            &target,
            &answer(&[("entorno", FormValue::String("dev".into()))])
        ));
    }

    #[test]
    fn lista_de_formularios_anade_reemplaza_y_quita() {
        let first = form_with(vec![]);
        let second = form_with(vec![]);
        let mut second = second;
        second.id = "frm_2".into();
        assert_eq!(
            upsert_agent_form(std::slice::from_ref(&first), second.clone()),
            vec![first.clone(), second]
        );

        let mut updated = form_with(vec![]);
        updated.title = "Actualizado".into();
        assert_eq!(
            upsert_agent_form(std::slice::from_ref(&first), updated.clone()),
            vec![updated]
        );

        let input = vec![first];
        assert_eq!(remove_agent_form(&input, "frm_otro"), input);
        assert!(remove_agent_form(&input, "frm_1").is_empty());
    }
}
