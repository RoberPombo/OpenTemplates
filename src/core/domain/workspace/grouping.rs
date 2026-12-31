//! Agrupación de workspaces por repositorio, portada de
//! `OpenConfApp/src/domain/workspace/grouping.ts`.

use std::collections::HashMap;

use crate::core::model::{Repo, Workspace};

#[derive(Debug, Clone)]
pub struct WorkspaceGroup {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub items: Vec<Workspace>,
}

/// Agrupa por repositorio en el orden de la lista de repos; los sueltos y
/// repositorios desconocidos caen al final en el grupo `Sin repo`.
pub fn group_workspaces_by_repo(workspaces: &[Workspace], repos: &[Repo]) -> Vec<WorkspaceGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut by_repo: HashMap<String, Vec<Workspace>> = HashMap::new();
    for workspace in workspaces {
        let key = workspace.repo_id.clone().unwrap_or_default();
        if !by_repo.contains_key(&key) {
            order.push(key.clone());
        }
        by_repo.entry(key).or_default().push(workspace.clone());
    }

    let mut result = Vec::new();
    for repo in repos {
        if let Some(items) = by_repo.remove(&repo.id)
            && !items.is_empty()
        {
            result.push(WorkspaceGroup {
                key: repo.id.clone(),
                title: repo.name.clone(),
                subtitle: Some(repo.path.clone()),
                items,
            });
        }
    }

    let mut leftovers = Vec::new();
    for key in order {
        if let Some(items) = by_repo.remove(&key) {
            leftovers.extend(items);
        }
    }
    if !leftovers.is_empty() {
        result.push(WorkspaceGroup {
            key: String::new(),
            title: "Sin repo".into(),
            subtitle: None,
            items: leftovers,
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::WorkspaceMode;

    fn repo(id: &str, name: &str, path: &str) -> Repo {
        Repo {
            id: id.into(),
            name: name.into(),
            path: path.into(),
            remote: None,
            provider: "github".into(),
            main_branch: "main".into(),
            profile_id: None,
            bootstrap: vec![],
            created_at: 0,
            updated_at: 0,
        }
    }

    fn workspace(id: &str, repo_id: Option<&str>) -> Workspace {
        Workspace {
            id: id.into(),
            name: id.into(),
            repo_id: repo_id.map(str::to_string),
            project_path: format!("/{id}"),
            mode: WorkspaceMode::Worktree,
            ..Default::default()
        }
    }

    #[test]
    fn agrupa_por_repo_en_orden_de_repos_con_titulo_y_subtitulo() {
        let repo_a = repo("rA", "Alpha", "/alpha");
        let repo_b = repo("rB", "Beta", "/beta");
        let w1 = workspace("w1", Some("rB"));
        let w2 = workspace("w2", Some("rA"));
        let w3 = workspace("w3", Some("rA"));
        let groups = group_workspaces_by_repo(&[w1, w2, w3], &[repo_a.clone(), repo_b.clone()]);
        assert_eq!(
            groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
            vec!["rA", "rB"]
        );
        assert_eq!(groups[0].title, "Alpha");
        assert_eq!(groups[0].subtitle.as_deref(), Some("/alpha"));
        assert_eq!(
            groups[0].items.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            vec!["w2", "w3"]
        );
        assert_eq!(
            groups[1].items.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            vec!["w1"]
        );
    }

    #[test]
    fn repos_sin_workspaces_no_generan_grupo() {
        let repo_a = repo("rA", "Alpha", "/alpha");
        let repo_b = repo("rB", "Beta", "/beta");
        let groups = group_workspaces_by_repo(&[workspace("w1", Some("rA"))], &[repo_a, repo_b]);
        assert_eq!(groups.len(), 1);
    }

    #[test]
    fn sueltos_y_desconocidos_caen_en_sin_repo_al_final() {
        let repo_a = repo("rA", "Alpha", "/alpha");
        let loose = workspace("w1", None);
        let orphan = workspace("w2", Some("fantasma"));
        let grouped = workspace("w3", Some("rA"));
        let groups = group_workspaces_by_repo(&[loose, orphan, grouped], &[repo_a]);
        assert_eq!(
            groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(),
            vec!["Alpha", "Sin repo"]
        );
        assert_eq!(groups[1].key, "");
        assert_eq!(
            groups[1].items.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            vec!["w1", "w2"]
        );
        assert_eq!(groups[1].subtitle, None);
    }

    #[test]
    fn sin_workspaces_devuelve_vacio() {
        let repo_a = repo("rA", "Alpha", "/alpha");
        assert!(group_workspaces_by_repo(&[], &[repo_a]).is_empty());
    }
}
