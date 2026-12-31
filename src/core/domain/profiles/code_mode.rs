//! Code Mode en los perfiles, portado de `profiles/codeMode.ts`.
//!
//! opencode trae `execute` activo mientras ninguna regla de permisos lo deniegue.
//! El perfil apaga Code Mode con la misma regla que entiende el motor, sin
//! guardar un booleano aparte.

use serde_json::{Value, json};

/// Regla que apaga Code Mode (`execute`) en la config de opencode.
pub fn is_execute_deny(rule: &Value) -> bool {
    let Some(entry) = rule.as_object() else {
        return false;
    };
    entry.get("action").and_then(Value::as_str) == Some("execute")
        && entry.get("resource").and_then(Value::as_str) == Some("*")
        && entry.get("effect").and_then(Value::as_str) == Some("deny")
}

pub fn code_mode_enabled(permissions: &[Value]) -> bool {
    !permissions.iter().any(is_execute_deny)
}

/// Enciende o apaga Code Mode conservando el resto de reglas del perfil.
pub fn with_code_mode(permissions: &[Value], enabled: bool) -> Vec<Value> {
    let mut rest: Vec<Value> = permissions
        .iter()
        .filter(|rule| !is_execute_deny(rule))
        .cloned()
        .collect();
    if !enabled {
        rest.push(json!({ "action": "execute", "resource": "*", "effect": "deny" }));
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_reglas_execute_esta_activo() {
        assert!(code_mode_enabled(&[]));
        assert!(code_mode_enabled(&[
            json!({ "action": "edit", "resource": "*", "effect": "deny" })
        ]));
    }

    #[test]
    fn la_regla_execute_deny_lo_apaga() {
        assert!(!code_mode_enabled(&[
            json!({ "action": "execute", "resource": "*", "effect": "deny" })
        ]));
        assert!(code_mode_enabled(&[
            json!({ "action": "execute", "resource": "/tmp/**", "effect": "deny" })
        ]));
    }

    #[test]
    fn encender_y_apagar_conserva_el_resto_de_reglas_y_no_duplica() {
        let base = vec![json!({ "action": "edit", "resource": "*", "effect": "deny" })];
        let off = with_code_mode(&base, false);
        assert_eq!(
            off,
            vec![
                base[0].clone(),
                json!({ "action": "execute", "resource": "*", "effect": "deny" })
            ]
        );
        assert_eq!(with_code_mode(&off, false).len(), 2);
        assert_eq!(with_code_mode(&off, true), base);
    }

    #[test]
    fn ignora_reglas_que_no_son_objetos() {
        let rules = vec![Value::Null, json!("execute"), json!(42)];
        assert!(code_mode_enabled(&rules));
        let kept = vec![Value::Null, json!("execute")];
        assert_eq!(with_code_mode(&kept, true), kept);
    }
}
