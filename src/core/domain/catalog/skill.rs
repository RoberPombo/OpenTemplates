//! Catálogo de skills: utilidades puras portadas de `catalog/skillCatalog.ts`.
//!
//! Reutiliza la normalización de repositorios y subcarpetas de
//! `core::skill_catalog`; aquí viven altas de fuente, búsqueda, enlaces y
//! etiquetas.

use std::collections::HashSet;

use crate::core::domain::catalog::unique_slug_with_suffix;
use crate::core::domain::shared::slugify;
use crate::core::skill_catalog::{CatalogInstallResult, CatalogSkill, SkillCatalogSource};

const MAX_NAME_LENGTH: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillCatalogDraft {
    pub name: String,
    pub repo: String,
    pub subpath: String,
}

impl Default for SkillCatalogDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            repo: String::new(),
            subpath: String::new(),
        }
    }
}

/// Acepta `owner/repo`, `https://…` y `git@host:owner/repo`.
pub fn normalize_catalog_repo(raw: &str) -> Option<String> {
    crate::core::skill_catalog::normalize_repo(raw).ok()
}

/// Subcarpeta relativa; `Ok(None)` si viene vacía.
pub fn normalize_catalog_subpath(raw: Option<&str>) -> Result<Option<String>, String> {
    crate::core::skill_catalog::normalize_subpath(raw)
}

/// Id estable y único dentro del catálogo; sirve también como carpeta destino.
pub fn unique_catalog_source_id<I, S>(repo: &str, subpath: Option<&str>, existing_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let repo_slug = slugify(repo);
    let mut parts = vec![if repo_slug.is_empty() {
        "fuente".to_string()
    } else {
        repo_slug
    }];
    if let Some(subpath) = subpath {
        let sub_slug = slugify(subpath);
        if !sub_slug.is_empty() {
            parts.push(sub_slug);
        }
    }
    let base = parts.join("-");
    unique_slug_with_suffix(&base, existing_ids)
}

pub fn build_catalog_source(
    draft: &SkillCatalogDraft,
    existing: &[SkillCatalogSource],
    now_seconds: u64,
) -> Result<SkillCatalogSource, String> {
    let repo = normalize_catalog_repo(&draft.repo)
        .ok_or("El repositorio debe ser owner/repo o una URL git válida.")?;
    let subpath = normalize_catalog_subpath(Some(&draft.subpath))?;
    if let Some(duplicate) = existing.iter().find(|source| {
        source.repo.eq_ignore_ascii_case(&repo) && source.subpath.as_deref() == subpath.as_deref()
    }) {
        return Err(format!(
            "Ese repositorio ya está en el catálogo como «{}».",
            duplicate.name
        ));
    }
    let repo_name = repo.rsplit('/').next().unwrap_or(&repo);
    let trimmed_name = draft.name.trim();
    let name = if trimmed_name.is_empty() {
        if repo_name.is_empty() {
            &repo
        } else {
            repo_name
        }
    } else {
        trimmed_name
    };
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "El nombre no puede pasar de {MAX_NAME_LENGTH} caracteres."
        ));
    }
    Ok(SkillCatalogSource {
        id: unique_catalog_source_id(
            &repo,
            subpath.as_deref(),
            existing.iter().map(|source| source.id.as_str()),
        ),
        name: name.to_string(),
        repo,
        subpath,
        added_at: now_seconds,
    })
}

pub fn search_catalog_skills(skills: &[CatalogSkill], query: &str) -> Vec<CatalogSkill> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return skills.to_vec();
    }
    skills
        .iter()
        .filter(|skill| {
            let haystack = format!(
                "{} {} {} {} {}",
                skill.id, skill.name, skill.description, skill.repo, skill.subpath
            )
            .to_lowercase();
            haystack.contains(&needle)
        })
        .cloned()
        .collect()
}

pub fn installed_catalog_skill_ids(skills: &[CatalogSkill]) -> HashSet<String> {
    skills
        .iter()
        .filter(|skill| skill.installed)
        .map(|skill| skill.id.clone())
        .collect()
}

fn starts_with_ignore_case(value: &str, prefix: &str) -> bool {
    value
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn is_github_owner_repo(value: &str) -> bool {
    let mut parts = value.split('/');
    let Some(owner) = parts.next() else {
        return false;
    };
    let Some(repo) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return false;
    }
    let valid = |part: &str| {
        part.chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-'))
    };
    valid(owner) && valid(repo)
}

fn encode_uri_component(part: &str) -> String {
    let mut encoded = String::new();
    for byte in part.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric()
            || matches!(ch, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            encoded.push(ch);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Enlace navegable a GitHub cuando el repo es de GitHub; `None` si no se puede.
pub fn catalog_github_url(repo: &str, subpath: Option<&str>) -> Option<String> {
    let ssh_prefix = "git@github.com:";
    let base = if starts_with_ignore_case(repo, ssh_prefix) {
        let rest = repo.get(ssh_prefix.len()..)?;
        if rest.is_empty() {
            return None;
        }
        format!("https://github.com/{rest}")
    } else if starts_with_ignore_case(repo, "https://github.com/")
        || starts_with_ignore_case(repo, "http://github.com/")
    {
        repo.trim_end_matches('/').to_string()
    } else if is_github_owner_repo(repo) {
        format!("https://github.com/{repo}")
    } else {
        return None;
    };
    let encoded_parts: Vec<String> = subpath
        .unwrap_or_default()
        .split('/')
        .filter(|part| !part.is_empty())
        .map(encode_uri_component)
        .collect();
    let path = encoded_parts.join("/");
    if path.is_empty() {
        Some(base)
    } else {
        Some(format!("{base}/tree/HEAD/{path}"))
    }
}

fn install_status_label(status: &str) -> &'static str {
    match status {
        "installed" => "instalada",
        "overwritten" => "sobrescrita",
        "skipped" => "omitida",
        _ => "error",
    }
}

/// Etiqueta corta para el resultado de una instalación.
pub fn catalog_install_label(result: &CatalogInstallResult) -> &'static str {
    install_status_label(&result.status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: &str, name: &str, repo: &str, subpath: Option<&str>) -> SkillCatalogSource {
        SkillCatalogSource {
            id: id.into(),
            name: name.into(),
            repo: repo.into(),
            subpath: subpath.map(str::to_string),
            added_at: 1,
        }
    }

    fn skill(overrides: impl FnOnce(&mut CatalogSkill)) -> CatalogSkill {
        let mut item = CatalogSkill {
            id: "reviewer".into(),
            name: "Reviewer".into(),
            description: "Revisa cambios".into(),
            subpath: "skills/reviewer".into(),
            source_id: "openai".into(),
            repo: "openai/skills".into(),
            installed: false,
        };
        overrides(&mut item);
        item
    }

    #[test]
    fn acepta_owner_repo_urls_https_y_git_y_quita_git() {
        assert_eq!(
            normalize_catalog_repo(" openai/skills/ "),
            Some("openai/skills".into())
        );
        assert_eq!(
            normalize_catalog_repo("https://github.com/openai/skills.git"),
            Some("https://github.com/openai/skills".into())
        );
        assert_eq!(
            normalize_catalog_repo("git@github.com:openai/skills.git"),
            Some("git@github.com:openai/skills".into())
        );
    }

    #[test]
    fn rechaza_rutas_locales_espacios_y_traversal() {
        assert_eq!(normalize_catalog_repo("file:///tmp/repo"), None);
        assert_eq!(normalize_catalog_repo("/tmp/repo"), None);
        assert_eq!(normalize_catalog_repo("openai skills"), None);
        assert_eq!(normalize_catalog_repo("../repo"), None);
        assert_eq!(normalize_catalog_repo("-oops"), None);
        assert_eq!(normalize_catalog_repo(""), None);
    }

    #[test]
    fn la_subcarpeta_es_relativa_y_sin_puntos_punto() {
        assert_eq!(
            normalize_catalog_subpath(Some("skills/alpha")),
            Ok(Some("skills/alpha".into()))
        );
        assert_eq!(
            normalize_catalog_subpath(Some(" skills/alpha ")),
            Ok(Some("skills/alpha".into()))
        );
        assert_eq!(normalize_catalog_subpath(Some("")), Ok(None));
        assert_eq!(normalize_catalog_subpath(None), Ok(None));
        assert!(normalize_catalog_subpath(Some("../fuera")).is_err());
        assert!(normalize_catalog_subpath(Some("a\\b")).is_err());
        assert!(normalize_catalog_subpath(Some("/absoluta")).is_err());
        assert!(normalize_catalog_subpath(Some("skills/")).is_err());
        assert!(normalize_catalog_subpath(Some("skills//alpha")).is_err());
    }

    #[test]
    fn el_id_de_fuente_es_estable_y_unico() {
        assert_eq!(
            unique_catalog_source_id("openai/skills", Some("skills"), Vec::<String>::new()),
            "openai-skills-skills"
        );
        assert_eq!(
            unique_catalog_source_id("openai/skills", Some("skills"), ["openai-skills-skills"]),
            "openai-skills-skills-2"
        );
        assert_eq!(
            unique_catalog_source_id("", Some(""), Vec::<String>::new()),
            "fuente"
        );
    }

    #[test]
    fn normaliza_usa_el_nombre_del_repo_y_persiste_el_timestamp() {
        let built = build_catalog_source(
            &SkillCatalogDraft {
                name: String::new(),
                repo: "openai/skills.git".into(),
                subpath: " skills ".into(),
            },
            &[source("openai", "OpenAI Skills", "openai/skills", None)],
            123,
        )
        .expect("fuente válida");
        assert_eq!(
            built,
            SkillCatalogSource {
                id: "openai-skills-skills".into(),
                name: "skills".into(),
                repo: "openai/skills".into(),
                subpath: Some("skills".into()),
                added_at: 123,
            }
        );
    }

    #[test]
    fn rechaza_una_fuente_duplicada_y_un_nombre_demasiado_largo() {
        let existing = source("openai", "OpenAI Skills", "openai/skills", None);
        let duplicate = build_catalog_source(
            &SkillCatalogDraft {
                name: "Otra".into(),
                repo: "openai/skills".into(),
                subpath: String::new(),
            },
            &[existing],
            1,
        )
        .unwrap_err();
        assert!(duplicate.contains("ya está"));

        let too_long = build_catalog_source(
            &SkillCatalogDraft {
                name: "x".repeat(121),
                repo: "otro/repo".into(),
                subpath: String::new(),
            },
            &[],
            1,
        )
        .unwrap_err();
        assert!(too_long.contains("120"));
    }

    #[test]
    fn busca_por_nombre_descripcion_repo_y_ruta() {
        let items = vec![
            skill(|_| {}),
            skill(|item| {
                item.id = "writer".into();
                item.name = "Writer".into();
                item.description = "Redacta".into();
            }),
        ];
        assert_eq!(search_catalog_skills(&items, "revisa").len(), 1);
        assert_eq!(search_catalog_skills(&items, "openai/skills").len(), 2);
        assert_eq!(search_catalog_skills(&items, "  ").len(), 2);
        assert_eq!(search_catalog_skills(&items, "nada").len(), 0);
    }

    #[test]
    fn detecta_instaladas() {
        let items = vec![
            skill(|item| item.installed = true),
            skill(|item| item.id = "writer".into()),
        ];
        let installed = installed_catalog_skill_ids(&items);
        assert_eq!(installed.len(), 1);
        assert!(installed.contains("reviewer"));
    }

    #[test]
    fn construye_el_enlace_de_github_con_la_subcarpeta_codificada() {
        assert_eq!(
            catalog_github_url("openai/skills", None),
            Some("https://github.com/openai/skills".into())
        );
        assert_eq!(
            catalog_github_url("openai/skills", Some("skills/reviewer")),
            Some("https://github.com/openai/skills/tree/HEAD/skills/reviewer".into())
        );
        assert_eq!(
            catalog_github_url("https://github.com/openai/skills", Some("a b")),
            Some("https://github.com/openai/skills/tree/HEAD/a%20b".into())
        );
        assert_eq!(
            catalog_github_url("git@github.com:openai/skills", None),
            Some("https://github.com/openai/skills".into())
        );
        assert_eq!(catalog_github_url("https://gitlab.com/a/b", None), None);
        assert_eq!(catalog_github_url("file:///tmp/repo", None), None);
    }

    #[test]
    fn etiqueta_los_resultados_de_instalacion() {
        let label = |status: &str| {
            catalog_install_label(&CatalogInstallResult {
                id: "a".into(),
                status: status.into(),
                path: None,
                message: None,
            })
        };
        assert_eq!(label("installed"), "instalada");
        assert_eq!(label("overwritten"), "sobrescrita");
        assert_eq!(label("skipped"), "omitida");
        assert_eq!(label("error"), "error");
    }
}
