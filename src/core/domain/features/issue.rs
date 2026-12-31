//! Issue abierto de GitHub y su paso al `IssueRef` de la feature, portado de
//! `OpenConfApp/src/domain/features/issue.ts`.

use crate::core::model::{GitHubIssue, IssueRef};

pub const DEFAULT_ISSUE_TEXT_LIMIT: usize = 160;

/// Guarda solo lo que necesita la feature; etiquetas y autor son de la lista.
pub fn to_issue_ref(issue: &GitHubIssue) -> IssueRef {
    IssueRef {
        number: issue.number,
        title: issue.title.clone(),
        url: if issue.url.is_empty() {
            None
        } else {
            Some(issue.url.clone())
        },
        body: if issue.body.trim().is_empty() {
            None
        } else {
            Some(issue.body.clone())
        },
    }
}

/// Resumen de una línea para la lista del selector, sin volcar el cuerpo.
pub fn short_issue_text(value: &str, limit: usize) -> String {
    let text = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let length = text.chars().count();
    if length <= limit {
        return text;
    }
    let keep = limit.saturating_sub(1);
    let mut short: String = text.chars().take(keep).collect();
    short.push('…');
    short
}

pub fn same_issue(a: Option<&GitHubIssue>, b: Option<&GitHubIssue>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(left), Some(right)) => left.number == right.number && left.url == right.url,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue() -> GitHubIssue {
        GitHubIssue {
            number: 12,
            title: "Cobro roto".into(),
            labels: vec!["bug".into(), "pagos".into()],
            author: "ana".into(),
            url: "https://github.com/acme/app/issues/12".into(),
            body: "El pago falla.\n\nDetalle".into(),
            body_truncated: false,
        }
    }

    #[test]
    fn to_issue_ref_keeps_number_title_url_and_body() {
        let reference = to_issue_ref(&issue());
        assert_eq!(reference.number, 12);
        assert_eq!(reference.title, "Cobro roto");
        assert_eq!(
            reference.url.as_deref(),
            Some("https://github.com/acme/app/issues/12")
        );
        assert_eq!(reference.body.as_deref(), Some("El pago falla.\n\nDetalle"));
    }

    #[test]
    fn empty_body_and_url_become_none() {
        let reference = to_issue_ref(&GitHubIssue {
            url: String::new(),
            body: "   ".into(),
            ..issue()
        });
        assert!(reference.url.is_none());
        assert!(reference.body.is_none());
    }

    #[test]
    fn short_issue_text_collapses_whitespace_and_truncates() {
        let body = format!("linea uno\n\nlinea dos {}", "x".repeat(200));
        let text = short_issue_text(&body, 40);
        assert!(text.contains("linea uno linea dos"));
        assert!(text.chars().count() <= 40);
        assert!(text.ends_with('…'));

        assert_eq!(short_issue_text("  hola   mundo ", 160), "hola mundo");
        assert_eq!(short_issue_text("hola", 4), "hola");
        assert_eq!(short_issue_text("hola", 3), "ho…");
    }

    #[test]
    fn same_issue_compares_number_and_url() {
        let base = issue();
        assert!(same_issue(Some(&base), Some(&issue())));
        let other_title = GitHubIssue {
            title: "otro".into(),
            ..issue()
        };
        assert!(same_issue(Some(&base), Some(&other_title)));
        let other_number = GitHubIssue {
            number: 13,
            ..issue()
        };
        assert!(!same_issue(Some(&base), Some(&other_number)));
        assert!(same_issue(None, None));
        assert!(!same_issue(Some(&base), None));
        assert!(!same_issue(None, Some(&base)));
    }
}
