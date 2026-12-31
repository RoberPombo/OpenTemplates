//! Política de aplicación de ajustes del workspace, portada de
//! `OpenConfApp/src/domain/workspace/config.ts`.
//!
//! Decide qué MCPs quitar/añadir y cuándo hace falta recargar la configuración
//! del servidor.

use std::collections::HashSet;

/// Compara dos conjuntos de nombres manteniendo la semántica original: las
/// longitudes brutas cuentan (los duplicados importan) y el orden no.
pub fn same_set(a: &[String], b: &[String]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let set: HashSet<&String> = a.iter().collect();
    b.iter().all(|value| set.contains(value))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpDiff {
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// Diferencias entre dos listas de MCPs en orden de primera aparición y sin
/// operaciones repetidas por duplicados.
pub fn diff_mcps(before: &[String], after: &[String]) -> McpDiff {
    let before_set: HashSet<&String> = before.iter().collect();
    let after_set: HashSet<&String> = after.iter().collect();

    let mut removed = Vec::new();
    let mut seen_before = HashSet::new();
    for name in before {
        if seen_before.insert(name) && !after_set.contains(name) {
            removed.push(name.clone());
        }
    }

    let mut added = Vec::new();
    let mut seen_after = HashSet::new();
    for name in after {
        if seen_after.insert(name) && !before_set.contains(name) {
            added.push(name.clone());
        }
    }

    McpDiff { removed, added }
}

pub struct ConfigReloadInput<'a> {
    pub before_skills: &'a [String],
    pub after_skills: &'a [String],
    pub before_model: Option<&'a str>,
    pub after_model: &'a str,
}

/// Skills o modelo cambiaron → el servidor debe recargar su configuración.
pub fn config_needs_reload(input: &ConfigReloadInput<'_>) -> bool {
    let skills_changed = !same_set(input.before_skills, input.after_skills);
    let model_changed = input.before_model.unwrap_or("") != input.after_model.trim();
    skills_changed || model_changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn same_set_ignora_el_orden() {
        assert!(same_set(&strings(&["a", "b"]), &strings(&["b", "a"])));
    }

    #[test]
    fn same_set_compara_longitudes_brutas_y_duplicados() {
        assert!(!same_set(&strings(&["a", "a"]), &strings(&["a"])));
        assert!(same_set(&strings(&["a", "a"]), &strings(&["a", "a"])));
        assert!(!same_set(&strings(&["a"]), &strings(&["a", "b"])));
        assert!(!same_set(&strings(&["a", "b"]), &strings(&["a", "c"])));
        assert!(same_set(&[], &[]));
    }

    #[test]
    fn diff_mcps_conserva_orden_y_omite_duplicados() {
        assert_eq!(
            diff_mcps(&strings(&["a", "b", "c"]), &strings(&["b", "d"])),
            McpDiff {
                removed: strings(&["a", "c"]),
                added: strings(&["d"]),
            }
        );
        assert_eq!(
            diff_mcps(&strings(&["a", "b"]), &strings(&["b", "a"])),
            McpDiff {
                removed: vec![],
                added: vec![],
            }
        );
        assert_eq!(
            diff_mcps(&[], &strings(&["a"])),
            McpDiff {
                removed: vec![],
                added: strings(&["a"]),
            }
        );
        assert_eq!(
            diff_mcps(&strings(&["a"]), &[]),
            McpDiff {
                removed: strings(&["a"]),
                added: vec![],
            }
        );
        assert_eq!(
            diff_mcps(&strings(&["a", "a", "b"]), &strings(&["b", "b"])),
            McpDiff {
                removed: strings(&["a"]),
                added: vec![],
            }
        );
    }

    #[test]
    fn config_needs_reload_skills_y_modelo() {
        let before_skills = strings(&["s1"]);
        fn input<'a>(
            before_skills: &'a [String],
            after_skills: &'a [String],
            before_model: Option<&'a str>,
            after_model: &'a str,
        ) -> ConfigReloadInput<'a> {
            ConfigReloadInput {
                before_skills,
                after_skills,
                before_model,
                after_model,
            }
        }
        assert!(!config_needs_reload(&input(
            &before_skills,
            &before_skills,
            Some("anthropic/claude"),
            "anthropic/claude"
        )));

        let duplicated = strings(&["s1", "s1"]);
        assert!(config_needs_reload(&ConfigReloadInput {
            before_skills: &before_skills,
            after_skills: &duplicated,
            before_model: Some("anthropic/claude"),
            after_model: "anthropic/claude",
        }));
        let changed = strings(&["s2"]);
        assert!(config_needs_reload(&ConfigReloadInput {
            before_skills: &before_skills,
            after_skills: &changed,
            before_model: Some("anthropic/claude"),
            after_model: "anthropic/claude",
        }));
        assert!(config_needs_reload(&ConfigReloadInput {
            before_skills: &before_skills,
            after_skills: &[],
            before_model: Some("anthropic/claude"),
            after_model: "anthropic/claude",
        }));

        assert!(config_needs_reload(&input(
            &before_skills,
            &before_skills,
            Some("anthropic/claude"),
            "openai/gpt"
        )));
        assert!(!config_needs_reload(&input(
            &before_skills,
            &before_skills,
            None,
            ""
        )));
        assert!(!config_needs_reload(&input(
            &before_skills,
            &before_skills,
            None,
            "  "
        )));
        assert!(!config_needs_reload(&input(
            &before_skills,
            &before_skills,
            Some("anthropic/claude"),
            " anthropic/claude "
        )));
        assert!(config_needs_reload(&input(
            &before_skills,
            &before_skills,
            None,
            "x"
        )));
    }
}
