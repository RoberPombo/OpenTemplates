//! Propuesta de bootstrap para el alta de una feature, portada de
//! `OpenConfApp/src/domain/features/bootstrap.ts`.
//!
//! Mezcla lo que el repo ya tiene configurado a mano con los candidatos que
//! detecta el backend. Solo decide qué rutas se aceptan; no lee contenido ni
//! toca disco.

use std::collections::{HashMap, HashSet};

use crate::core::bootstrap_candidates::BootstrapCandidate;
use crate::core::model::BootstrapEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapProposal {
    pub path: String,
    pub mode: String,
    pub required: bool,
    /// `configured` o `detected`.
    pub source: String,
    pub kind: Option<String>,
}

/// Lo configurado manda; lo detectado se añade sin duplicar y sin marcar.
pub fn propose_bootstrap(
    existing: &[BootstrapEntry],
    candidates: &[BootstrapCandidate],
) -> Vec<BootstrapProposal> {
    let mut proposals = Vec::new();
    let mut seen = HashSet::new();

    for entry in existing {
        let path = entry.path.trim();
        if path.is_empty() || !seen.insert(path.to_string()) {
            continue;
        }
        proposals.push(BootstrapProposal {
            path: path.to_string(),
            mode: entry.mode.clone(),
            required: entry.required,
            source: "configured".into(),
            kind: None,
        });
    }

    for candidate in candidates {
        let path = candidate.path.trim();
        if path.is_empty() || !seen.insert(path.to_string()) {
            continue;
        }
        proposals.push(BootstrapProposal {
            path: path.to_string(),
            mode: "copy".into(),
            required: false,
            source: "detected".into(),
            kind: Some(candidate.kind.clone()),
        });
    }

    proposals
}

/// Clave estable para las decisiones de una casilla, separada por repo.
pub fn bootstrap_key(repo_id: &str, path: &str) -> String {
    format!("{repo_id}\u{0000}{path}")
}

pub fn is_proposal_accepted(
    proposal: &BootstrapProposal,
    repo_id: &str,
    decisions: &HashMap<String, bool>,
) -> bool {
    decisions
        .get(&bootstrap_key(repo_id, &proposal.path))
        .copied()
        .unwrap_or(proposal.source == "configured")
}

pub fn accepted_bootstrap(
    proposals: &[BootstrapProposal],
    accepted: &HashSet<String>,
) -> Vec<BootstrapEntry> {
    proposals
        .iter()
        .filter(|proposal| accepted.contains(&proposal.path))
        .map(|proposal| BootstrapEntry {
            path: proposal.path.clone(),
            mode: proposal.mode.clone(),
            required: proposal.required,
        })
        .collect()
}

/// Entradas finales de un repo: lo marcado por el usuario o, por defecto, lo
/// configurado.
pub fn decisions_to_bootstrap(
    repo_id: &str,
    proposals: &[BootstrapProposal],
    decisions: &HashMap<String, bool>,
) -> Vec<BootstrapEntry> {
    let accepted = proposals
        .iter()
        .filter(|proposal| is_proposal_accepted(proposal, repo_id, decisions))
        .map(|proposal| proposal.path.clone())
        .collect::<HashSet<_>>();
    accepted_bootstrap(proposals, &accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured() -> BootstrapEntry {
        BootstrapEntry {
            path: ".env".into(),
            mode: "copy".into(),
            required: true,
        }
    }

    fn candidates() -> Vec<BootstrapCandidate> {
        vec![
            BootstrapCandidate {
                path: ".env".into(),
                kind: "env".into(),
            },
            BootstrapCandidate {
                path: ".env.local".into(),
                kind: "env".into(),
            },
            BootstrapCandidate {
                path: "docker-compose.override.yml".into(),
                kind: "override".into(),
            },
        ]
    }

    #[test]
    fn keeps_configured_and_adds_detected_without_duplicates() {
        let proposals = propose_bootstrap(&[configured()], &candidates());
        let paths: Vec<&str> = proposals.iter().map(|item| item.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![".env", ".env.local", "docker-compose.override.yml"]
        );
        assert_eq!(
            proposals[0],
            BootstrapProposal {
                path: ".env".into(),
                mode: "copy".into(),
                required: true,
                source: "configured".into(),
                kind: None,
            }
        );
        assert_eq!(
            proposals[1],
            BootstrapProposal {
                path: ".env.local".into(),
                mode: "copy".into(),
                required: false,
                source: "detected".into(),
                kind: Some("env".into()),
            }
        );
        assert_eq!(proposals[2].source, "detected");
        assert_eq!(proposals[2].kind.as_deref(), Some("override"));
    }

    #[test]
    fn accepts_only_configured_by_default() {
        let proposals = propose_bootstrap(&[configured()], &candidates());
        let decisions = HashMap::new();
        assert_eq!(
            decisions_to_bootstrap("repo-1", &proposals, &decisions),
            vec![configured()]
        );
    }

    #[test]
    fn accepts_marked_and_allows_discarding_configured() {
        let proposals = propose_bootstrap(&[configured()], &candidates());
        let decisions = HashMap::from([
            (bootstrap_key("repo-1", ".env"), false),
            (bootstrap_key("repo-1", ".env.local"), true),
        ]);
        assert_eq!(
            decisions_to_bootstrap("repo-1", &proposals, &decisions),
            vec![BootstrapEntry {
                path: ".env.local".into(),
                mode: "copy".into(),
                required: false,
            }]
        );
        assert!(!is_proposal_accepted(
            &proposals[1],
            "repo-1",
            &HashMap::new()
        ));
        assert!(is_proposal_accepted(
            &proposals[0],
            "repo-1",
            &HashMap::new()
        ));
    }

    #[test]
    fn no_entries_when_nothing_to_propose() {
        assert!(propose_bootstrap(&[], &[]).is_empty());
        assert!(decisions_to_bootstrap("repo-1", &[], &HashMap::new()).is_empty());
        let accepted = HashSet::new();
        assert!(accepted_bootstrap(&[], &accepted).is_empty());
    }

    #[test]
    fn ignores_empty_and_duplicate_backend_paths() {
        let existing = vec![BootstrapEntry {
            path: " .env ".into(),
            mode: "copy".into(),
            required: false,
        }];
        let candidates = vec![
            BootstrapCandidate {
                path: ".env".into(),
                kind: "env".into(),
            },
            BootstrapCandidate {
                path: "  ".into(),
                kind: "env".into(),
            },
            BootstrapCandidate {
                path: ".env.local".into(),
                kind: "env".into(),
            },
        ];
        let proposals = propose_bootstrap(&existing, &candidates);
        let paths: Vec<&str> = proposals.iter().map(|item| item.path.as_str()).collect();
        assert_eq!(paths, vec![".env", ".env.local"]);
        assert_eq!(bootstrap_key("repo-1", ".env"), "repo-1\0.env");
    }
}
