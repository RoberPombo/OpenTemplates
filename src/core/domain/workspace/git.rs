//! Flujo git del panel de cambios, portado de
//! `OpenConfApp/src/domain/workspace/git.ts`.
//!
//! Todo es puro: el adaptador recibe la salida cruda de git y aquí se parsea y
//! se decide qué se puede hacer.
//!
//! Reglas duras que también aplica Rust:
//! - nunca se commitea sin cambios preparados ni sin mensaje;
//! - nunca se usa `--no-verify` ni `--force`;
//! - un hook que falla se muestra y detiene el flujo.

use std::collections::HashMap;

/// Estado visible de un fichero, ya resuelto a partir de los códigos XY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Conflicted,
    Untracked,
    Typechange,
}

/// Fila del listado de git status, con su lado staged y su lado de trabajo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitFileEntry {
    pub path: String,
    /// Ruta anterior en renombrados y copias.
    pub old_path: Option<String>,
    pub status: GitFileStatus,
    /// Código del índice (X); `None` si no hay cambio preparado.
    pub index: Option<String>,
    /// Código del árbol de trabajo (Y); `None` si no hay cambio pendiente.
    pub worktree: Option<String>,
    /// Hay cambios en el índice que entrarían en el commit.
    pub staged: bool,
    pub additions: i64,
    pub deletions: i64,
    pub binary: bool,
}

/// Resumen del repositorio que acompaña al listado.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitStatus {
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub remote: Option<String>,
    pub main_branch: String,
    pub files: Vec<GitFileEntry>,
}

/// Estadísticas de un fichero no rastreado que calcula Rust al leerlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitUntrackedStat {
    pub path: String,
    pub additions: i64,
    pub binary: bool,
}

/// Salida cruda del comando `git_status`. El parseo vive en el dominio para
/// poder probarlo sin repositorio ni Tauri.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitStatusRaw {
    pub branch: Option<String>,
    pub upstream: Option<String>,
    /// Salida de `rev-list --left-right --count HEAD...@{upstream}`.
    pub ahead_behind: Option<String>,
    pub remote: Option<String>,
    pub main_branch: String,
    /// `git status --porcelain=v1 -z --untracked-files=all`.
    pub porcelain: String,
    /// `git diff HEAD --numstat -z`; incluye staged y no staged.
    pub numstat: String,
    pub untracked_stats: Vec<GitUntrackedStat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GitLineStat {
    pub additions: i64,
    pub deletions: i64,
    pub binary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommit {
    pub hash: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitResult {
    pub oid: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitMergeStatus {
    Merged,
    Empty,
    Conflict,
}

impl GitMergeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            GitMergeStatus::Merged => "merged",
            GitMergeStatus::Empty => "empty",
            GitMergeStatus::Conflict => "conflict",
        }
    }
}

/// Resultado de aplicar los cambios de un worktree sobre el workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitMergeResult {
    pub status: GitMergeStatus,
    pub files: usize,
    pub additions: i64,
    pub deletions: i64,
    pub conflicts: Vec<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitPushResult {
    pub branch: String,
    pub remote: String,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitPushTarget {
    pub branch: String,
    pub set_upstream: bool,
    pub remote: String,
    /// Texto para el botón, con la rama visible.
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AheadBehind {
    pub ahead: i64,
    pub behind: i64,
}

const CONFLICT_CODES: [&str; 7] = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"];

fn file_status_of(index: char, worktree: char) -> GitFileStatus {
    if index == '?' && worktree == '?' {
        return GitFileStatus::Untracked;
    }
    let pair = format!("{index}{worktree}");
    if CONFLICT_CODES.contains(&pair.as_str()) {
        return GitFileStatus::Conflicted;
    }
    if index == 'R' || worktree == 'R' {
        return GitFileStatus::Renamed;
    }
    if index == 'C' || worktree == 'C' {
        return GitFileStatus::Copied;
    }
    if index == 'A' || worktree == 'A' {
        return GitFileStatus::Added;
    }
    if index == 'D' || worktree == 'D' {
        return GitFileStatus::Deleted;
    }
    if index == 'T' || worktree == 'T' {
        return GitFileStatus::Typechange;
    }
    GitFileStatus::Modified
}

/// Parsea `git status --porcelain=v1 -z --untracked-files=all`.
/// En modo `-z` un renombrado ocupa dos registros: primero la ruta nueva y
/// después la antigua, sin comillas ni escapes.
pub fn parse_porcelain_status(raw: &str) -> Vec<GitFileEntry> {
    let tokens: Vec<&str> = raw.split('\0').collect();
    let mut files = Vec::new();
    let mut index = 0;

    while index < tokens.len() {
        let token = tokens[index];
        if token.is_empty() || token.chars().count() < 4 {
            index += 1;
            continue;
        }

        let mut chars = token.chars();
        let index_code = chars.next().unwrap_or(' ');
        let worktree_code = chars.next().unwrap_or(' ');
        if index_code == '!' && worktree_code == '!' {
            index += 1;
            continue;
        }
        let path: String = chars.skip(1).collect();

        let mut old_path = None;
        if matches!(index_code, 'R' | 'C') || matches!(worktree_code, 'R' | 'C') {
            if let Some(previous) = tokens.get(index + 1) {
                old_path = Some((*previous).to_string());
                index += 1;
            }
        }

        let untracked = index_code == '?' && worktree_code == '?';
        files.push(GitFileEntry {
            path,
            old_path,
            status: file_status_of(index_code, worktree_code),
            index: if untracked || index_code == ' ' {
                None
            } else {
                Some(index_code.to_string())
            },
            worktree: if untracked || worktree_code == ' ' {
                None
            } else {
                Some(worktree_code.to_string())
            },
            staged: !untracked && index_code != ' ' && index_code != '!',
            additions: 0,
            deletions: 0,
            binary: false,
        });
        index += 1;
    }

    files
}

fn parse_stat_number(value: &str) -> i64 {
    value.parse::<i64>().unwrap_or(0)
}

/// Parsea `git diff --numstat -z`. Un renombrado trae la ruta vacía y después
/// las dos rutas como registros separados; se indexa por la ruta nueva.
pub fn parse_numstat(raw: &str) -> HashMap<String, GitLineStat> {
    let mut stats = HashMap::new();
    let tokens: Vec<&str> = raw.split('\0').collect();
    let mut index = 0;

    while index < tokens.len() {
        let token = tokens[index];
        if token.is_empty() {
            index += 1;
            continue;
        }
        let Some(first_tab) = token.find('\t') else {
            index += 1;
            continue;
        };
        let Some(second_tab) = token[first_tab + 1..]
            .find('\t')
            .map(|position| first_tab + 1 + position)
        else {
            index += 1;
            continue;
        };

        let additions = &token[..first_tab];
        let deletions = &token[first_tab + 1..second_tab];
        let mut path = &token[second_tab + 1..];

        if path.is_empty() {
            // Renombrado/copia: el tercer campo vacío y luego las dos rutas.
            match tokens.get(index + 2) {
                Some(next) => {
                    path = next;
                    index += 2;
                }
                None => break,
            }
        }

        let binary = additions == "-" || deletions == "-";
        stats.insert(
            path.to_string(),
            GitLineStat {
                additions: if binary {
                    0
                } else {
                    parse_stat_number(additions)
                },
                deletions: if binary {
                    0
                } else {
                    parse_stat_number(deletions)
                },
                binary,
            },
        );
        index += 1;
    }

    stats
}

/// `git rev-list --left-right --count HEAD...@{upstream}`: primero ahead.
pub fn parse_ahead_behind(raw: Option<&str>) -> AheadBehind {
    let Some(raw) = raw else {
        return AheadBehind {
            ahead: 0,
            behind: 0,
        };
    };
    if raw.is_empty() {
        return AheadBehind {
            ahead: 0,
            behind: 0,
        };
    }
    let mut parts = raw.trim().split_whitespace();
    AheadBehind {
        ahead: parts
            .next()
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0),
        behind: parts
            .next()
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0),
    }
}

/// Cruza el estado de git con las estadísticas de líneas.
pub fn build_git_status(raw: &GitStatusRaw) -> GitStatus {
    let line_stats = parse_numstat(&raw.numstat);
    let untracked: HashMap<&str, &GitUntrackedStat> = raw
        .untracked_stats
        .iter()
        .map(|stat| (stat.path.as_str(), stat))
        .collect();
    let mut files = parse_porcelain_status(&raw.porcelain);
    for file in &mut files {
        if let Some(lines) = line_stats.get(&file.path) {
            file.additions = lines.additions;
            file.deletions = lines.deletions;
            file.binary = lines.binary;
        } else if let Some(stat) = untracked.get(file.path.as_str()) {
            file.additions = stat.additions;
            file.deletions = 0;
            file.binary = stat.binary;
        }
    }
    let AheadBehind { ahead, behind } = parse_ahead_behind(raw.ahead_behind.as_deref());
    GitStatus {
        branch: raw.branch.clone(),
        upstream: raw.upstream.clone(),
        ahead,
        behind,
        remote: raw.remote.clone(),
        main_branch: raw.main_branch.clone(),
        files,
    }
}

pub fn git_file_status_label(status: GitFileStatus) -> &'static str {
    match status {
        GitFileStatus::Added => "añadido",
        GitFileStatus::Modified => "modificado",
        GitFileStatus::Deleted => "borrado",
        GitFileStatus::Renamed => "renombrado",
        GitFileStatus::Copied => "copiado",
        GitFileStatus::Conflicted => "conflicto",
        GitFileStatus::Untracked => "sin seguimiento",
        GitFileStatus::Typechange => "tipo cambiado",
    }
}

pub fn git_file_status_code(status: GitFileStatus) -> &'static str {
    match status {
        GitFileStatus::Added => "A",
        GitFileStatus::Modified => "M",
        GitFileStatus::Deleted => "D",
        GitFileStatus::Renamed => "R",
        GitFileStatus::Copied => "C",
        GitFileStatus::Conflicted => "U",
        GitFileStatus::Untracked => "?",
        GitFileStatus::Typechange => "T",
    }
}

/// Cambios que no entrarían en el commit tal como está el índice.
pub fn unstaged_files(status: &GitStatus) -> Vec<&GitFileEntry> {
    status
        .files
        .iter()
        .filter(|file| file.status == GitFileStatus::Untracked || file.worktree.is_some())
        .collect()
}

pub fn staged_files(status: &GitStatus) -> Vec<&GitFileEntry> {
    status.files.iter().filter(|file| file.staged).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatusTotals {
    pub files: usize,
    pub staged: usize,
    pub additions: i64,
    pub deletions: i64,
}

pub fn status_totals(status: &GitStatus) -> StatusTotals {
    status.files.iter().fold(
        StatusTotals::default(),
        |mut totals, file| {
            totals.files += 1;
            if file.staged {
                totals.staged += 1;
            }
            totals.additions += file.additions;
            totals.deletions += file.deletions;
            totals
        },
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitCheck {
    Ok {
        unstaged: Vec<String>,
    },
    Error {
        error: String,
        /// Hay ficheros sin preparar y el usuario aún no lo ha confirmado.
        needs_confirmation: bool,
        unstaged: Option<Vec<String>>,
    },
}

impl CommitCheck {
    pub fn is_ok(&self) -> bool {
        matches!(self, CommitCheck::Ok { .. })
    }
}

/// Guarda previa al commit. Confirma si quedan cambios sin preparar para que no
/// se commitee por accidente lo que el usuario no ha revisado.
pub fn check_commit(status: &GitStatus, message: &str, confirmed_unstaged: bool) -> CommitCheck {
    if message.trim().is_empty() {
        return CommitCheck::Error {
            error: "Escribe un mensaje de commit.".into(),
            needs_confirmation: false,
            unstaged: None,
        };
    }
    if staged_files(status).is_empty() {
        return CommitCheck::Error {
            error: "No hay cambios preparados para el commit.".into(),
            needs_confirmation: false,
            unstaged: None,
        };
    }
    let conflicts: Vec<&GitFileEntry> = status
        .files
        .iter()
        .filter(|file| file.status == GitFileStatus::Conflicted)
        .collect();
    if !conflicts.is_empty() {
        let paths = conflicts
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return CommitCheck::Error {
            error: format!("Resuelve los conflictos antes de commitear: {paths}."),
            needs_confirmation: false,
            unstaged: None,
        };
    }
    let unstaged: Vec<String> = unstaged_files(status)
        .iter()
        .map(|file| file.path.clone())
        .collect();
    if !unstaged.is_empty() && !confirmed_unstaged {
        return CommitCheck::Error {
            error: format!(
                "Quedan {} archivo(s) sin preparar que no entrarán en el commit.",
                unstaged.len()
            ),
            needs_confirmation: true,
            unstaged: Some(unstaged),
        };
    }
    CommitCheck::Ok { unstaged }
}

/// Destino del push: publica la rama con `-u` si no tiene upstream o si el
/// upstream apunta a otra rama (p. ej. `origin/main` heredado al crear el
/// worktree); en ese caso `git push` normal falla.
pub fn push_target(status: &GitStatus) -> Result<GitPushTarget, String> {
    let Some(branch) = status.branch.as_deref() else {
        return Err("La rama está desacoplada; cambia a una rama antes de publicar.".into());
    };
    let remote = status
        .upstream
        .as_deref()
        .and_then(|upstream| upstream.split('/').next())
        .filter(|value| !value.is_empty())
        .unwrap_or("origin");
    if let Some(upstream) = status.upstream.as_deref() {
        let upstream_branch: String = upstream.chars().skip(remote.chars().count() + 1).collect();
        if upstream_branch == branch {
            return Ok(GitPushTarget {
                branch: branch.to_string(),
                set_upstream: false,
                remote: remote.to_string(),
                label: format!("Push a {upstream}"),
            });
        }
    }
    Ok(GitPushTarget {
        branch: branch.to_string(),
        set_upstream: true,
        remote: "origin".into(),
        label: format!("Publicar rama (push -u origin/{branch})"),
    })
}

/// Límite por defecto del diff en el prompt de mensaje de commit.
pub const COMMIT_DIFF_LIMIT: usize = 12_000;

/// Instrucción para `generate.text`; el diff staged se recorta si es enorme.
pub fn commit_message_prompt(diff: &str, limit: usize) -> String {
    let visible = if diff.chars().count() > limit {
        let mut truncated: String = diff.chars().take(limit).collect();
        truncated.push_str("\n\n[diff recortado por tamaño]");
        truncated
    } else {
        diff.to_string()
    };
    format!(
        "Genera un mensaje de commit para el diff preparado que viene al final.\n\
Usa conventional commits en español cuando tenga sentido (feat, fix, docs, test, chore…).\n\
Primera línea de 72 caracteres como máximo; añade cuerpo solo si aporta contexto.\n\
Responde únicamente con el mensaje, sin comillas ni bloques de código.\n\n\
{visible}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(files: Vec<GitFileEntry>) -> GitStatus {
        GitStatus {
            branch: Some("feat/x".into()),
            upstream: Some("origin/feat/x".into()),
            ahead: 0,
            behind: 0,
            remote: Some("git@github.com:acme/app.git".into()),
            main_branch: "main".into(),
            files,
        }
    }

    fn entry(
        path: &str,
        status: GitFileStatus,
        staged: bool,
        worktree: Option<&str>,
    ) -> GitFileEntry {
        GitFileEntry {
            path: path.into(),
            old_path: None,
            status,
            index: if staged { Some("M".into()) } else { None },
            worktree: worktree.map(str::to_string),
            staged,
            additions: 1,
            deletions: 0,
            binary: false,
        }
    }

    fn porcelain_sample() -> String {
        [
            " M notas.txt\0",
            "A  nuevo.ts\0",
            "?? sin-seguir.txt\0",
            "R  nuevo/nombre.ts\0viejo/nombre.ts\0",
            " D borrado.txt\0",
            "UU conflicto.txt\0",
            "MM ambos.txt\0",
        ]
        .join("")
    }

    #[test]
    fn parse_porcelain_distingue_estados() {
        let files = parse_porcelain_status(&porcelain_sample());
        let rows: Vec<(&str, GitFileStatus, bool)> = files
            .iter()
            .map(|file| (file.path.as_str(), file.status, file.staged))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("notas.txt", GitFileStatus::Modified, false),
                ("nuevo.ts", GitFileStatus::Added, true),
                ("sin-seguir.txt", GitFileStatus::Untracked, false),
                ("nuevo/nombre.ts", GitFileStatus::Renamed, true),
                ("borrado.txt", GitFileStatus::Deleted, false),
                ("conflicto.txt", GitFileStatus::Conflicted, true),
                ("ambos.txt", GitFileStatus::Modified, true),
            ]
        );
    }

    #[test]
    fn parse_porcelain_lee_renombrado_nuevo_y_antiguo() {
        let files = parse_porcelain_status("R  nuevo.ts\0viejo.ts\0");
        let renamed = &files[0];
        assert_eq!(renamed.path, "nuevo.ts");
        assert_eq!(renamed.old_path.as_deref(), Some("viejo.ts"));
        assert_eq!(renamed.index.as_deref(), Some("R"));
    }

    #[test]
    fn parse_porcelain_cambios_en_indice_y_arbol() {
        let files = parse_porcelain_status("MM ambos.txt\0");
        let file = &files[0];
        assert!(file.staged);
        assert_eq!(file.index.as_deref(), Some("M"));
        assert_eq!(file.worktree.as_deref(), Some("M"));
    }

    #[test]
    fn parse_porcelain_ignora_ignorados_y_tokens_cortos() {
        assert!(parse_porcelain_status("!! ignorado.log\0").is_empty());
        assert!(parse_porcelain_status("\0abc\0").is_empty());
    }

    #[test]
    fn parse_porcelain_copia_y_tipo_cambiado() {
        let copied = parse_porcelain_status("C  destino.ts\0origen.ts\0");
        assert_eq!(copied[0].status, GitFileStatus::Copied);
        assert_eq!(copied[0].old_path.as_deref(), Some("origen.ts"));
        let typechange = parse_porcelain_status(" T enlace\0");
        assert_eq!(typechange[0].status, GitFileStatus::Typechange);
    }

    #[test]
    fn parse_porcelain_renombrado_sin_registro_previo() {
        // `split('\0')` deja un token vacío final: la lógica original lo toma
        // como ruta antigua vacía.
        let files = parse_porcelain_status("R  nuevo.ts\0");
        assert_eq!(files[0].status, GitFileStatus::Renamed);
        assert_eq!(files[0].old_path.as_deref(), Some(""));
    }

    #[test]
    fn parse_numstat_suma_lineas_y_tolera_binarios_y_renombrados() {
        let stats = parse_numstat(
            "2\t1\tnotas.txt\x00-\t-\tbin.png\x000\t0\t\x00viejo.ts\x00nuevo.ts\x00",
        );
        assert_eq!(
            stats.get("notas.txt"),
            Some(&GitLineStat {
                additions: 2,
                deletions: 1,
                binary: false,
            })
        );
        assert_eq!(
            stats.get("bin.png"),
            Some(&GitLineStat {
                additions: 0,
                deletions: 0,
                binary: true,
            })
        );
        assert_eq!(
            stats.get("nuevo.ts"),
            Some(&GitLineStat {
                additions: 0,
                deletions: 0,
                binary: false,
            })
        );
        assert_eq!(stats.get("viejo.ts"), None);
    }

    #[test]
    fn parse_numstat_ignora_lineas_malformadas() {
        assert!(parse_numstat("sin-tabs\0a\tb\0").is_empty());
        assert!(parse_numstat("1\t2\t\0").is_empty());
    }

    #[test]
    fn parse_ahead_behind_lados() {
        assert_eq!(
            parse_ahead_behind(Some("3\t2")),
            AheadBehind {
                ahead: 3,
                behind: 2
            }
        );
        assert_eq!(
            parse_ahead_behind(Some("")),
            AheadBehind {
                ahead: 0,
                behind: 0
            }
        );
        assert_eq!(
            parse_ahead_behind(None),
            AheadBehind {
                ahead: 0,
                behind: 0
            }
        );
        assert_eq!(
            parse_ahead_behind(Some("x y")),
            AheadBehind {
                ahead: 0,
                behind: 0
            }
        );
    }

    #[test]
    fn build_git_status_cruza_fuentes() {
        let raw = GitStatusRaw {
            branch: Some("feat/x".into()),
            upstream: Some("origin/feat/x".into()),
            ahead_behind: Some("1\t2".into()),
            remote: Some("git@github.com:acme/app.git".into()),
            main_branch: "main".into(),
            porcelain: " M notas.txt\0?? sin-seguir.txt\0".into(),
            numstat: "2\t1\tnotas.txt\0".into(),
            untracked_stats: vec![GitUntrackedStat {
                path: "sin-seguir.txt".into(),
                additions: 4,
                binary: false,
            }],
        };
        let result = build_git_status(&raw);
        assert_eq!(result.ahead, 1);
        assert_eq!(result.behind, 2);
        assert_eq!(result.files[0].additions, 2);
        assert_eq!(result.files[0].deletions, 1);
        assert_eq!(result.files[1].additions, 4);
        assert_eq!(result.files[1].deletions, 0);
        assert_eq!(result.files[1].status, GitFileStatus::Untracked);
        assert_eq!(
            status_totals(&result),
            StatusTotals {
                files: 2,
                staged: 0,
                additions: 6,
                deletions: 1
            }
        );
    }

    #[test]
    fn check_commit_exige_mensaje_y_cambios_preparados() {
        assert_eq!(
            check_commit(&status(vec![]), " ", false),
            CommitCheck::Error {
                error: "Escribe un mensaje de commit.".into(),
                needs_confirmation: false,
                unstaged: None,
            }
        );
        assert_eq!(
            check_commit(
                &status(vec![entry(
                    "a",
                    GitFileStatus::Modified,
                    false,
                    Some("M")
                )]),
                "feat",
                false
            ),
            CommitCheck::Error {
                error: "No hay cambios preparados para el commit.".into(),
                needs_confirmation: false,
                unstaged: None,
            }
        );
    }

    #[test]
    fn check_commit_confirma_no_preparados() {
        let result = check_commit(
            &status(vec![
                entry("a.txt", GitFileStatus::Modified, true, None),
                entry("b.txt", GitFileStatus::Modified, false, Some("M")),
            ]),
            "feat: a",
            false,
        );
        assert!(!result.is_ok());
        assert_eq!(
            result,
            CommitCheck::Error {
                error: "Quedan 1 archivo(s) sin preparar que no entrarán en el commit.".into(),
                needs_confirmation: true,
                unstaged: Some(vec!["b.txt".into()]),
            }
        );
    }

    #[test]
    fn check_commit_rechaza_conflictos_aunque_haya_preparado() {
        let result = check_commit(
            &status(vec![
                entry("a.txt", GitFileStatus::Modified, true, None),
                entry("c.txt", GitFileStatus::Conflicted, true, Some("U")),
            ]),
            "feat: a",
            false,
        );
        match result {
            CommitCheck::Error { error, .. } => assert!(error.contains("conflictos")),
            CommitCheck::Ok { .. } => panic!("no debía pasar"),
        }
    }

    #[test]
    fn check_commit_pasa_con_confirmacion_explicita() {
        let result = check_commit(
            &status(vec![
                entry("a.txt", GitFileStatus::Modified, true, Some("M")),
                entry("b.txt", GitFileStatus::Untracked, false, None),
            ]),
            "feat: a",
            true,
        );
        assert_eq!(
            result,
            CommitCheck::Ok {
                unstaged: vec!["a.txt".into(), "b.txt".into()],
            }
        );
    }

    #[test]
    fn push_target_con_upstream() {
        assert_eq!(
            push_target(&status(vec![])),
            Ok(GitPushTarget {
                branch: "feat/x".into(),
                set_upstream: false,
                remote: "origin".into(),
                label: "Push a origin/feat/x".into(),
            })
        );
    }

    #[test]
    fn push_target_sin_upstream() {
        let mut current = status(vec![]);
        current.upstream = None;
        assert_eq!(
            push_target(&current),
            Ok(GitPushTarget {
                branch: "feat/x".into(),
                set_upstream: true,
                remote: "origin".into(),
                label: "Publicar rama (push -u origin/feat/x)".into(),
            })
        );
    }

    #[test]
    fn push_target_upstream_de_otra_rama() {
        let mut current = status(vec![]);
        current.branch = Some("test-github".into());
        current.upstream = Some("origin/main".into());
        assert_eq!(
            push_target(&current),
            Ok(GitPushTarget {
                branch: "test-github".into(),
                set_upstream: true,
                remote: "origin".into(),
                label: "Publicar rama (push -u origin/test-github)".into(),
            })
        );
    }

    #[test]
    fn push_target_sin_rama() {
        let mut current = status(vec![]);
        current.branch = None;
        assert_eq!(
            push_target(&current),
            Err("La rama está desacoplada; cambia a una rama antes de publicar.".into())
        );
    }

    #[test]
    fn etiquetas_y_codigos_de_estado() {
        let all = [
            (GitFileStatus::Added, "añadido", "A"),
            (GitFileStatus::Modified, "modificado", "M"),
            (GitFileStatus::Deleted, "borrado", "D"),
            (GitFileStatus::Renamed, "renombrado", "R"),
            (GitFileStatus::Copied, "copiado", "C"),
            (GitFileStatus::Conflicted, "conflicto", "U"),
            (GitFileStatus::Untracked, "sin seguimiento", "?"),
            (GitFileStatus::Typechange, "tipo cambiado", "T"),
        ];
        for (status, label, code) in all {
            assert_eq!(git_file_status_label(status), label);
            assert_eq!(git_file_status_code(status), code);
        }
    }

    #[test]
    fn commit_message_prompt_incluye_y_recorta_diff() {
        let prompt = commit_message_prompt("+linea", 100);
        assert!(prompt.contains("conventional commits"));
        assert!(prompt.contains("+linea"));

        let long_diff = "x".repeat(200);
        let long = commit_message_prompt(&long_diff, 100);
        assert!(long.contains("[diff recortado por tamaño]"));
        assert!(long.chars().count() < 600);
        assert!(!long.contains(&"x".repeat(150)));
    }
}
