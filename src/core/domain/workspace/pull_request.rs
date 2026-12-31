//! Modelo puro del pull request, portado de
//! `OpenConfApp/src/domain/workspace/pullRequest.ts`.
//!
//! Estado de `gh`, checks, revisiones y borrador del cuerpo a partir de los
//! commits de la rama. La presentación solo pinta y llama; el prompt que se
//! envía al agente se construye y recorta aquí.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhStatus {
    pub installed: bool,
    pub authenticated: bool,
    pub version: Option<String>,
    /// Mensaje claro cuando falta `gh` o la sesión de GitHub.
    pub message: Option<String>,
    pub docs_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestCheck {
    pub name: String,
    pub state: String,
    /// `passed`, `failed`, `pending` o `skipped`.
    pub bucket: String,
    pub url: Option<String>,
    pub workflow: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestReview {
    pub author: String,
    pub state: String,
    pub body: String,
    pub submitted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestComment {
    pub author: String,
    pub body: String,
    pub created_at: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestInfo {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub url: String,
    pub is_draft: bool,
    pub base_branch: String,
    pub head_branch: String,
    pub review_decision: Option<String>,
    pub reviews: Vec<PullRequestReview>,
    pub comments: Vec<PullRequestComment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestBody {
    pub title: String,
    pub body: String,
}

const COMMIT_LIMIT: usize = 30;
const BODY_LIMIT: usize = 400;
const PROMPT_LIMIT: usize = 4_000;

pub fn failed_checks(checks: &[PullRequestCheck]) -> Vec<&PullRequestCheck> {
    checks
        .iter()
        .filter(|check| check.bucket == "failed")
        .collect()
}

pub fn pending_checks(checks: &[PullRequestCheck]) -> Vec<&PullRequestCheck> {
    checks
        .iter()
        .filter(|check| check.bucket == "pending")
        .collect()
}

pub fn passed_checks(checks: &[PullRequestCheck]) -> Vec<&PullRequestCheck> {
    checks
        .iter()
        .filter(|check| check.bucket == "passed")
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChecksSummary {
    pub passed: usize,
    pub failed: usize,
    pub pending: usize,
    pub total: usize,
}

pub fn checks_summary(checks: &[PullRequestCheck]) -> ChecksSummary {
    ChecksSummary {
        passed: passed_checks(checks).len(),
        failed: failed_checks(checks).len(),
        pending: pending_checks(checks).len(),
        total: checks.len(),
    }
}

pub fn pr_state_label(state: &str) -> String {
    match state.to_uppercase().as_str() {
        "OPEN" => "abierta".into(),
        "CLOSED" => "cerrada".into(),
        "MERGED" => "fusionada".into(),
        _ => {
            let lower = state.to_lowercase();
            if lower.is_empty() {
                "desconocida".into()
            } else {
                lower
            }
        }
    }
}

fn truncate(value: &str, limit: usize) -> String {
    let text = value
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if text.chars().count() <= limit {
        return text;
    }
    let prefix: String = text.chars().take(limit.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}

fn first_line(value: &str) -> String {
    value
        .split('\n')
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCommit<'a> {
    pub subject: &'a str,
    pub body: Option<&'a str>,
}

pub struct DraftPullRequestInput<'a> {
    pub branch: &'a str,
    pub base: &'a str,
    pub commits: &'a [DraftCommit<'a>],
}

/// Borrador de PR desde los commits de la rama: el primer asunto es el título
/// y el resto se listan en el cuerpo. El usuario lo edita antes de crear nada.
pub fn draft_pull_request(input: &DraftPullRequestInput<'_>) -> PullRequestBody {
    let commits: Vec<&DraftCommit<'_>> = input.commits.iter().take(COMMIT_LIMIT).collect();
    let subjects: Vec<String> = commits
        .iter()
        .map(|commit| first_line(commit.subject))
        .filter(|subject| !subject.is_empty())
        .collect();
    let fallback = format!("Cambios en {}", input.branch);
    let title = truncate(
        subjects.first().map(String::as_str).unwrap_or(fallback.as_str()),
        72,
    );
    let bullets = if !subjects.is_empty() {
        subjects
            .iter()
            .map(|subject| format!("- {subject}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        format!("- Cambios de la rama `{}`", input.branch)
    };
    let notes = if commits.iter().any(|commit| {
        commit
            .body
            .map(|body| !body.trim().is_empty())
            .unwrap_or(false)
    }) {
        let joined = commits
            .iter()
            .filter_map(|commit| commit.body)
            .map(str::trim)
            .filter(|body| !body.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        format!("\n\n## Notas\n\n{}", truncate(&joined, 800))
    } else {
        String::new()
    };
    let footer = format!(
        "_Borrador generado desde {} commit(s) de `{}` contra `{}`._",
        commits.len(),
        input.branch,
        input.base
    );
    let body = [
        "## Qué".to_string(),
        String::new(),
        bullets,
        notes,
        String::new(),
        footer,
    ]
    .join("\n");
    PullRequestBody { title, body }
}

pub struct ReviewPromptInput<'a> {
    pub pull_request: Option<&'a PullRequestInfo>,
    pub checks: Option<&'a [PullRequestCheck]>,
    /// Si se pasa, se usa tal cual y no se filtra por `failed_checks`.
    pub failed: Option<&'a [PullRequestCheck]>,
    pub limit: Option<usize>,
}

/// Prompt para el agente con los checks fallidos y los comentarios de revisión.
/// Recorta cada texto y el total: nunca se vuelca un log de CI entero.
pub fn build_review_prompt(input: &ReviewPromptInput<'_>) -> String {
    let limit = input.limit.unwrap_or(PROMPT_LIMIT);
    let failed: Vec<&PullRequestCheck> = match input.failed {
        Some(failed) => failed.iter().collect(),
        None => input
            .checks
            .unwrap_or(&[])
            .iter()
            .filter(|check| check.bucket == "failed")
            .collect(),
    };
    let (review_lines, comment_lines) = match input.pull_request {
        Some(pull_request) => {
            let reviews: Vec<String> = pull_request
                .reviews
                .iter()
                .filter(|review| !review.body.trim().is_empty())
                .map(|review| {
                    format!(
                        "- {} ({}): {}",
                        review.author,
                        review.state,
                        truncate(&review.body, BODY_LIMIT)
                    )
                })
                .collect();
            let comments: Vec<String> = pull_request
                .comments
                .iter()
                .filter(|comment| !comment.body.trim().is_empty())
                .map(|comment| {
                    format!(
                        "- {}: {}",
                        comment.author,
                        truncate(&comment.body, BODY_LIMIT)
                    )
                })
                .collect();
            (reviews, comments)
        }
        None => (Vec::new(), Vec::new()),
    };
    let failed_lines: Vec<String> = failed
        .iter()
        .map(|check| {
            let workflow = match check.workflow.as_deref() {
                Some(workflow) if !workflow.is_empty() => format!("{workflow} / "),
                _ => String::new(),
            };
            let url = match check.url.as_deref() {
                Some(url) if !url.is_empty() => format!(" ({url})"),
                _ => String::new(),
            };
            format!("- {workflow}{}: {}{url}", check.name, check.state)
        })
        .collect();

    let header = match input.pull_request {
        Some(pull_request) => format!(
            "Revisa y corrige los problemas de la pull request #{} «{}» ({}).",
            pull_request.number, pull_request.title, pull_request.url
        ),
        None => "Revisa y corrige los problemas de la pull request de esta rama.".to_string(),
    };

    let mut blocks = vec![header];
    if !failed_lines.is_empty() {
        blocks.push(String::new());
        blocks.push("Checks fallidos:".into());
        blocks.extend(failed_lines.iter().cloned());
    }
    if !review_lines.is_empty() {
        blocks.push(String::new());
        blocks.push("Comentarios de revisión:".into());
        blocks.extend(review_lines.iter().cloned());
    }
    if !comment_lines.is_empty() {
        blocks.push(String::new());
        blocks.push("Comentarios de la PR:".into());
        blocks.extend(comment_lines.iter().cloned());
    }
    if failed_lines.is_empty() && review_lines.is_empty() && comment_lines.is_empty() {
        return String::new();
    }
    blocks.push(String::new());
    blocks.push(
        "Haz los cambios necesarios, ejecuta las comprobaciones que puedas y resume qué has tocado."
            .into(),
    );

    let prompt = blocks.join("\n");
    if prompt.chars().count() <= limit {
        return prompt;
    }
    let prefix: String = prompt.chars().take(limit.saturating_sub(20)).collect();
    format!("{}\n\n… (recortado)", prefix.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, state: &str, bucket: &str) -> PullRequestCheck {
        PullRequestCheck {
            name: name.into(),
            state: state.into(),
            bucket: bucket.into(),
            url: Some("https://ci.example/1".into()),
            workflow: Some("CI".into()),
        }
    }

    fn pull_request() -> PullRequestInfo {
        PullRequestInfo {
            number: 12,
            title: "Flujo git".into(),
            state: "OPEN".into(),
            url: "https://github.com/acme/app/pull/12".into(),
            is_draft: false,
            base_branch: "develop".into(),
            head_branch: "feat/git-y-pr".into(),
            review_decision: Some("CHANGES_REQUESTED".into()),
            reviews: vec![PullRequestReview {
                author: "ana".into(),
                state: "CHANGES_REQUESTED".into(),
                body: "falta un test para el hook".into(),
                submitted_at: Some("2026-01-01T00:00:00Z".into()),
            }],
            comments: vec![PullRequestComment {
                author: "luis".into(),
                body: "revisa los renombrados".into(),
                created_at: Some("2026-01-02T00:00:00Z".into()),
                url: Some("https://github.com/acme/app/pull/12#c1".into()),
            }],
        }
    }

    #[test]
    fn checks_filtran_por_bucket_y_resumen() {
        let checks = [
            check("tests", "FAILURE", "failed"),
            check("lint", "SUCCESS", "passed"),
            check("deploy", "PENDING", "pending"),
        ];
        assert_eq!(
            failed_checks(&checks)
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["tests"]
        );
        assert_eq!(
            passed_checks(&checks)
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["lint"]
        );
        assert_eq!(
            pending_checks(&checks)
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["deploy"]
        );
        assert_eq!(
            checks_summary(&checks),
            ChecksSummary {
                passed: 1,
                failed: 1,
                pending: 1,
                total: 3,
            }
        );
    }

    #[test]
    fn buckets_desconocidos_no_cuentan_como_fallo() {
        assert_eq!(
            failed_checks(&[check("tests", "CANCELLED", "failed")]).len(),
            1
        );
        assert!(failed_checks(&[check("tests", "FAILURE", "skipped")]).is_empty());
    }

    #[test]
    fn draft_usa_primer_asunto_y_lista_commits() {
        let commits = [
            DraftCommit {
                subject: "feat(git): stage por fichero",
                body: None,
            },
            DraftCommit {
                subject: "test(git): cubre renombrados",
                body: Some(""),
            },
        ];
        let draft = draft_pull_request(&DraftPullRequestInput {
            branch: "feat/git-y-pr",
            base: "develop",
            commits: &commits,
        });
        assert_eq!(draft.title, "feat(git): stage por fichero");
        assert!(draft.body.contains("- feat(git): stage por fichero"));
        assert!(draft.body.contains("- test(git): cubre renombrados"));
        assert!(draft.body.contains("2 commit(s)"));
        assert!(!draft.body.contains("## Notas"));
    }

    #[test]
    fn draft_sin_commits_usa_rama() {
        let draft = draft_pull_request(&DraftPullRequestInput {
            branch: "feat/vacia",
            base: "main",
            commits: &[],
        });
        assert_eq!(draft.title, "Cambios en feat/vacia");
        assert!(draft.body.contains("Cambios de la rama"));
    }

    #[test]
    fn draft_recorta_titulo_limita_commits_y_añade_notas() {
        let subjects: Vec<String> = (0..40)
            .map(|index| format!("commit {index} {}", "x".repeat(90)))
            .collect();
        let bodies: Vec<String> = (0..40).map(|_| String::new()).collect();
        let commits: Vec<DraftCommit<'_>> = subjects
            .iter()
            .zip(bodies.iter())
            .map(|(subject, body)| DraftCommit {
                subject,
                body: Some(body),
            })
            .collect();
        let draft = draft_pull_request(&DraftPullRequestInput {
            branch: "x",
            base: "main",
            commits: &commits,
        });
        assert!(draft.title.chars().count() <= 72);
        assert_eq!(draft.body.matches("- commit").count(), 30);

        let with_body = [DraftCommit {
            subject: "feat: algo",
            body: Some("  detalle\ncon espacios  "),
        }];
        let draft = draft_pull_request(&DraftPullRequestInput {
            branch: "b",
            base: "main",
            commits: &with_body,
        });
        assert!(draft.body.contains("## Notas"));
        assert!(draft.body.contains("detalle con espacios"));
    }

    #[test]
    fn review_prompt_incluye_checks_revisiones_y_comentarios() {
        let pr = pull_request();
        let checks = [
            check("tests", "FAILURE", "failed"),
            check("lint", "SUCCESS", "passed"),
        ];
        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&pr),
            checks: Some(&checks),
            failed: None,
            limit: None,
        });
        assert!(prompt.contains("pull request #12"));
        assert!(prompt.contains("tests: FAILURE"));
        assert!(prompt.contains("https://ci.example/1"));
        assert!(!prompt.contains("lint"));
        assert!(prompt.contains("ana (CHANGES_REQUESTED): falta un test para el hook"));
        assert!(prompt.contains("luis: revisa los renombrados"));
    }

    #[test]
    fn review_prompt_recorta_cuerpos_y_total() {
        let long = "x".repeat(5_000);
        let pr = PullRequestInfo {
            reviews: vec![PullRequestReview {
                author: "ana".into(),
                state: "COMMENTED".into(),
                body: long.clone(),
                submitted_at: None,
            }],
            comments: vec![],
            ..pull_request()
        };
        let checks = [check("tests", "FAILURE", "failed")];
        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&pr),
            checks: Some(&checks),
            failed: None,
            limit: None,
        });
        assert!(prompt.chars().count() <= 4_000);
        assert!(prompt.contains('…'));
        assert!(!prompt.contains(&"x".repeat(500)));

        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&pr),
            checks: Some(&checks),
            failed: None,
            limit: Some(260),
        });
        assert!(prompt.chars().count() <= 260);
        assert!(prompt.ends_with("… (recortado)"));

        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&PullRequestInfo {
                reviews: vec![PullRequestReview {
                    author: "ana".into(),
                    state: "COMMENTED".into(),
                    body: "y".repeat(5_000),
                    submitted_at: None,
                }],
                comments: vec![],
                ..pull_request()
            }),
            checks: Some(&[]),
            failed: None,
            limit: Some(10_000),
        });
        assert!(prompt.chars().count() < 800);
    }

    #[test]
    fn review_prompt_vacio_si_nada_que_corregir() {
        let pr = PullRequestInfo {
            reviews: vec![],
            comments: vec![],
            ..pull_request()
        };
        let passed = [check("tests", "SUCCESS", "passed")];
        assert_eq!(
            build_review_prompt(&ReviewPromptInput {
                pull_request: Some(&pr),
                checks: Some(&passed),
                failed: None,
                limit: None,
            }),
            ""
        );
        assert_eq!(
            build_review_prompt(&ReviewPromptInput {
                pull_request: None,
                checks: Some(&[]),
                failed: None,
                limit: None,
            }),
            ""
        );
    }

    #[test]
    fn review_prompt_usa_failed_explicito_sin_filtrar() {
        let pr = pull_request();
        let failed = [check("custom", "ERROR", "skipped")];
        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&pr),
            checks: None,
            failed: Some(&failed),
            limit: None,
        });
        assert!(prompt.contains("custom: ERROR"));
    }

    #[test]
    fn review_prompt_sin_workflow_ni_url() {
        let pr = pull_request();
        let checks = [PullRequestCheck {
            name: "tests".into(),
            state: "FAILURE".into(),
            bucket: "failed".into(),
            url: None,
            workflow: None,
        }];
        let prompt = build_review_prompt(&ReviewPromptInput {
            pull_request: Some(&pr),
            checks: Some(&checks),
            failed: None,
            limit: None,
        });
        assert!(prompt.contains("- tests: FAILURE\n"));
    }

    #[test]
    fn etiqueta_estados_de_pr() {
        assert_eq!(pr_state_label("OPEN"), "abierta");
        assert_eq!(pr_state_label("MERGED"), "fusionada");
        assert_eq!(pr_state_label("CLOSED"), "cerrada");
        assert_eq!(pr_state_label("open"), "abierta");
        assert_eq!(pr_state_label("DRAFT"), "draft");
        assert_eq!(pr_state_label(""), "desconocida");
    }
}
