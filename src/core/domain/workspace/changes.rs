//! Modelo puro del panel de cambios y ficheros, portado de
//! `OpenConfApp/src/domain/workspace/changes.ts`.
//!
//! Estados de git, resumen por fichero, parseo de parches unificados y árbol de
//! ficheros. Sin React ni HTTP.

/// Estado de un fichero respecto a la referencia (`git diff --name-status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileChangeStatus {
    Added,
    Deleted,
    Modified,
}

/// Fila del listado: lo que da `vcs.status` y la cabecera de un parche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChangeSummary {
    pub file: String,
    pub additions: i64,
    pub deletions: i64,
    pub status: FileChangeStatus,
}

/// Fichero con su parche unificado (`vcs.diff` o `session.diff`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub file: String,
    pub additions: i64,
    pub deletions: i64,
    pub status: FileChangeStatus,
    pub patch: String,
    /// El servidor dejó de listar o comprobar entradas (carpeta incompleta).
    pub more: Option<bool>,
}

impl FileChange {
    pub fn summary(&self) -> FileChangeSummary {
        FileChangeSummary {
            file: self.file.clone(),
            additions: self.additions,
            deletions: self.deletions,
            status: self.status,
        }
    }
}

/// Contadores agregados que pinta la cabecera del panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChangesSummary {
    pub files: usize,
    pub additions: i64,
    pub deletions: i64,
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
}

pub fn summarize_changes(files: &[FileChangeSummary]) -> ChangesSummary {
    let mut summary = ChangesSummary {
        files: files.len(),
        ..Default::default()
    };
    for file in files {
        summary.additions += file.additions;
        summary.deletions += file.deletions;
        match file.status {
            FileChangeStatus::Added => summary.added += 1,
            FileChangeStatus::Modified => summary.modified += 1,
            FileChangeStatus::Deleted => summary.deleted += 1,
        }
    }
    summary
}

/// Etiqueta en español del estado, para el chip y los `title`.
pub fn change_status_label(status: FileChangeStatus) -> &'static str {
    match status {
        FileChangeStatus::Added => "añadido",
        FileChangeStatus::Deleted => "borrado",
        FileChangeStatus::Modified => "modificado",
    }
}

/// Inicial que usa el chip compacto del listado.
pub fn change_status_code(status: FileChangeStatus) -> &'static str {
    match status {
        FileChangeStatus::Added => "A",
        FileChangeStatus::Deleted => "D",
        FileChangeStatus::Modified => "M",
    }
}

pub fn file_display_name(file: &str) -> String {
    match file.split('/').filter(|part| !part.is_empty()).last() {
        Some(name) => name.to_string(),
        None => file.to_string(),
    }
}

pub fn file_directory(file: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').filter(|part| !part.is_empty()).collect();
    parts.pop();
    parts.join("/")
}

/// Una línea del visor: contexto, alta, baja o metadatos del parche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Add,
    Delete,
    Hunk,
    Meta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffHighlight {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
    pub old_line: Option<i64>,
    pub new_line: Option<i64>,
    /// Tramos intra-línea que cambiaron respecto a la línea emparejada.
    pub highlight: Option<DiffHighlight>,
}

const META_PREFIXES: [&str; 14] = [
    "diff --git ",
    "index ",
    "new file mode ",
    "deleted file mode ",
    "old mode ",
    "new mode ",
    "similarity index ",
    "dissimilarity index ",
    "rename from ",
    "rename to ",
    "copy from ",
    "copy to ",
    "Binary files ",
    "GIT binary patch",
];

fn is_meta_line(line: &str) -> bool {
    line.starts_with("--- ")
        || line.starts_with("+++ ")
        || line.starts_with("\\ No newline")
        || META_PREFIXES
            .iter()
            .any(|prefix| line.starts_with(prefix))
}

fn parse_digits_prefix(value: &str) -> Option<(i64, &str)> {
    let digits_len = value
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    if digits_len == 0 {
        return None;
    }
    let number = value[..digits_len].parse::<i64>().ok()?;
    Some((number, &value[digits_len..]))
}

fn skip_optional_count(value: &str) -> Option<&str> {
    if let Some(rest) = value.strip_prefix(',') {
        let (_, rest) = parse_digits_prefix(rest)?;
        Some(rest)
    } else {
        Some(value)
    }
}

/// `^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@`
fn parse_hunk_header(line: &str) -> Option<(i64, i64)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old_start, rest) = parse_digits_prefix(rest)?;
    let rest = skip_optional_count(rest)?;
    let rest = rest.strip_prefix(" +")?;
    let (new_start, rest) = parse_digits_prefix(rest)?;
    let rest = skip_optional_count(rest)?;
    rest.strip_prefix(" @@")?;
    Some((old_start, new_start))
}

/// Convierte un parche unificado en líneas con numeración de ambos lados.
/// Tolera parches truncados y entradas que no son un diff: lo que no reconoce
/// queda como metadato, nunca rompe el visor.
pub fn parse_patch(patch: &str) -> Vec<DiffLine> {
    if patch.is_empty() {
        return Vec::new();
    }
    let normalized = patch.replace("\r\n", "\n");
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }

    let mut result = Vec::new();
    let mut old_line: i64 = 0;
    let mut new_line: i64 = 0;
    let mut in_hunk = false;

    for line in lines {
        if let Some((old_start, new_start)) = parse_hunk_header(line) {
            in_hunk = true;
            old_line = old_start;
            new_line = new_start;
            result.push(DiffLine {
                kind: DiffLineKind::Hunk,
                text: line.to_string(),
                old_line: None,
                new_line: None,
                highlight: None,
            });
            continue;
        }
        if line.starts_with("diff --git ") {
            in_hunk = false;
            result.push(DiffLine {
                kind: DiffLineKind::Meta,
                text: line.to_string(),
                old_line: None,
                new_line: None,
                highlight: None,
            });
            continue;
        }
        if !in_hunk && is_meta_line(line) {
            result.push(DiffLine {
                kind: DiffLineKind::Meta,
                text: line.to_string(),
                old_line: None,
                new_line: None,
                highlight: None,
            });
            continue;
        }
        if line.starts_with('\\') {
            result.push(DiffLine {
                kind: DiffLineKind::Meta,
                text: line.to_string(),
                old_line: None,
                new_line: None,
                highlight: None,
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix('+') {
            result.push(DiffLine {
                kind: DiffLineKind::Add,
                text: rest.to_string(),
                old_line: None,
                new_line: Some(new_line),
                highlight: None,
            });
            new_line += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix('-') {
            result.push(DiffLine {
                kind: DiffLineKind::Delete,
                text: rest.to_string(),
                old_line: Some(old_line),
                new_line: None,
                highlight: None,
            });
            old_line += 1;
            continue;
        }
        if in_hunk && (line.starts_with(' ') || line.is_empty()) {
            result.push(DiffLine {
                kind: DiffLineKind::Context,
                text: line.get(1..).unwrap_or("").to_string(),
                old_line: Some(old_line),
                new_line: Some(new_line),
                highlight: None,
            });
            old_line += 1;
            new_line += 1;
            continue;
        }
        result.push(DiffLine {
            kind: DiffLineKind::Meta,
            text: line.to_string(),
            old_line: None,
            new_line: None,
            highlight: None,
        });
    }
    mark_inline_changes(&mut result);
    result
}

/// Tramos que difieren entre una línea borrada y su pareja añadida.
/// Los índices son posiciones de carácter (Unicode), no bytes.
fn changed_spans(before: &str, after: &str) -> (Option<DiffHighlight>, Option<DiffHighlight>) {
    let before: Vec<char> = before.chars().collect();
    let after: Vec<char> = after.chars().collect();
    let max = before.len().min(after.len());
    let mut prefix = 0;
    while prefix < max && before[prefix] == after[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < max - prefix
        && before[before.len() - 1 - suffix] == after[after.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_end = before.len() - suffix;
    let next_end = after.len() - suffix;
    let partial = |start: usize, end: usize, length: usize| {
        end > start && !(start == 0 && end == length)
    };
    let old = if partial(prefix, old_end, before.len()) {
        Some(DiffHighlight {
            start: prefix,
            end: old_end,
        })
    } else {
        None
    };
    let next = if partial(prefix, next_end, after.len()) {
        Some(DiffHighlight {
            start: prefix,
            end: next_end,
        })
    } else {
        None
    };
    (old, next)
}

/// Empareja bloques consecutivos de líneas borradas y añadidas para resaltar
/// solo el trozo que cambió dentro de cada línea, no la línea entera.
fn mark_inline_changes(lines: &mut [DiffLine]) {
    let mut index = 0;
    while index < lines.len() {
        if lines[index].kind != DiffLineKind::Delete {
            index += 1;
            continue;
        }
        let delete_start = index;
        while index < lines.len() && lines[index].kind == DiffLineKind::Delete {
            index += 1;
        }
        let add_start = index;
        while index < lines.len() && lines[index].kind == DiffLineKind::Add {
            index += 1;
        }
        let pairs = (add_start - delete_start).min(index - add_start);
        for offset in 0..pairs {
            let (old_span, next_span) = {
                let removed = &lines[delete_start + offset];
                let added = &lines[add_start + offset];
                changed_spans(&removed.text, &added.text)
            };
            if let Some(span) = old_span {
                lines[delete_start + offset].highlight = Some(span);
            }
            if let Some(span) = next_span {
                lines[add_start + offset].highlight = Some(span);
            }
        }
    }
}

/// Entrada del árbol de ficheros (`file.list`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEntryType {
    File,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTreeEntry {
    pub path: String,
    pub kind: FileEntryType,
}

fn fold_sort_char(ch: char) -> char {
    match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'ē' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

fn sort_key(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(fold_sort_char)
        .collect()
}

/// Directorios antes que ficheros y orden alfabético dentro de cada grupo.
pub fn sort_file_entries(entries: &[FileTreeEntry]) -> Vec<FileTreeEntry> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| {
        if a.kind != b.kind {
            return if a.kind == FileEntryType::Directory {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        sort_key(&file_display_name(&a.path)).cmp(&sort_key(&file_display_name(&b.path)))
    });
    sorted
}

/// Contenido ya decodificado de `file.read`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileContentKind {
    Text,
    Binary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileContent {
    pub kind: FileContentKind,
    pub text: String,
    pub bytes: usize,
    pub truncated: bool,
}

/// Tope de visualización; el servidor no ofrece rangos, así que se corta aquí.
pub const FILE_CONTENT_LIMIT: usize = 256 * 1024;

/// Payload de entrada de `file.read` (texto o bytes ya decodificados).
#[derive(Debug, Clone, Copy)]
pub enum FilePayload<'a> {
    Text(&'a str),
    Bytes(&'a [u8]),
}

impl<'a> From<&'a str> for FilePayload<'a> {
    fn from(value: &'a str) -> Self {
        FilePayload::Text(value)
    }
}

impl<'a> From<&'a [u8]> for FilePayload<'a> {
    fn from(value: &'a [u8]) -> Self {
        FilePayload::Bytes(value)
    }
}

fn looks_binary(bytes: &[u8]) -> bool {
    let sample = bytes.len().min(8_000);
    bytes[..sample].contains(&0)
}

/// Decodifica `file.read` como texto o marca binario. Corta en `limit` bytes y
/// avisa de que el fichero continúa, para no bloquear la UI con ficheros
/// grandes.
pub fn decode_file_content(payload: Option<FilePayload<'_>>, limit: usize) -> FileContent {
    let bytes: &[u8] = match payload {
        None => {
            return FileContent {
                kind: FileContentKind::Binary,
                text: String::new(),
                bytes: 0,
                truncated: false,
            };
        }
        Some(FilePayload::Text(text)) => text.as_bytes(),
        Some(FilePayload::Bytes(bytes)) => bytes,
    };
    if looks_binary(bytes) {
        return FileContent {
            kind: FileContentKind::Binary,
            text: String::new(),
            bytes: bytes.len(),
            truncated: false,
        };
    }
    let visible_len = bytes.len().min(limit);
    let visible = &bytes[..visible_len];
    FileContent {
        kind: FileContentKind::Text,
        text: String::from_utf8_lossy(visible).into_owned(),
        bytes: bytes.len(),
        truncated: bytes.len() > visible_len,
    }
}

/// Eventos del servidor que indican fin de turno y, por tanto, cambios nuevos.
pub fn is_turn_end_event(event_type: &str) -> bool {
    matches!(
        event_type,
        "session.idle"
            | "session.execution.succeeded"
            | "session.execution.failed"
            | "session.execution.interrupted"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(overrides: FileChange) -> FileChange {
        overrides
    }

    fn sample_change(file: &str, status: FileChangeStatus, additions: i64, deletions: i64) -> FileChange {
        change(FileChange {
            file: file.into(),
            additions,
            deletions,
            status,
            patch: String::new(),
            more: None,
        })
    }

    const PATCH: &str = "diff --git a/notas.txt b/notas.txt
index 15bf608..56b2a8c 100644
--- a/notas.txt
+++ b/notas.txt
@@ -1,3 +1,4 @@
 uno
-dos
+dos cambiado
 tres
+cuatro
";

    #[test]
    fn summarize_changes_suma_y_separa_por_estado() {
        let changes = [
            sample_change("src/a.ts", FileChangeStatus::Modified, 2, 1),
            sample_change("nuevo.ts", FileChangeStatus::Added, 5, 0),
            sample_change("viejo.ts", FileChangeStatus::Deleted, 0, 4),
        ];
        let summaries: Vec<FileChangeSummary> = changes.iter().map(FileChange::summary).collect();
        assert_eq!(
            summarize_changes(&summaries),
            ChangesSummary {
                files: 3,
                additions: 7,
                deletions: 5,
                added: 1,
                modified: 1,
                deleted: 1,
            }
        );
    }

    #[test]
    fn summarize_changes_vacio() {
        assert_eq!(summarize_changes(&[]), ChangesSummary::default());
    }

    #[test]
    fn etiquetas_y_rutas() {
        assert_eq!(change_status_label(FileChangeStatus::Added), "añadido");
        assert_eq!(change_status_label(FileChangeStatus::Modified), "modificado");
        assert_eq!(change_status_label(FileChangeStatus::Deleted), "borrado");
        assert_eq!(change_status_code(FileChangeStatus::Added), "A");
        assert_eq!(change_status_code(FileChangeStatus::Modified), "M");
        assert_eq!(change_status_code(FileChangeStatus::Deleted), "D");

        assert_eq!(file_display_name("src/domain/chat/stream.ts"), "stream.ts");
        assert_eq!(file_directory("src/domain/chat/stream.ts"), "src/domain/chat");
        assert_eq!(file_display_name("README.md"), "README.md");
        assert_eq!(file_directory("README.md"), "");
        assert_eq!(file_display_name(""), "");
        assert_eq!(file_directory("///"), "");
    }

    #[test]
    fn parse_patch_marca_tramos_intra_linea() {
        let lines = parse_patch(
            "@@ -1,2 +1,2 @@\n-alfa beta gamma\n+alfa BETA gamma\n-color: red;\n+color: blue;\n",
        );
        let find = |text: &str| {
            lines
                .iter()
                .find(|line| line.text == text)
                .unwrap_or_else(|| panic!("no está {text}"))
        };
        assert_eq!(find("alfa beta gamma").highlight, Some(DiffHighlight { start: 5, end: 9 }));
        assert_eq!(find("alfa BETA gamma").highlight, Some(DiffHighlight { start: 5, end: 9 }));
        assert_eq!(find("color: red;").highlight, Some(DiffHighlight { start: 7, end: 10 }));
        assert_eq!(find("color: blue;").highlight, Some(DiffHighlight { start: 7, end: 11 }));
    }

    #[test]
    fn parse_patch_insercion_pura_y_alta_sin_pareja() {
        let lines = parse_patch("@@ -1 +1 @@\n-foo\n+foobar\n+independiente\n");
        let find = |text: &str| lines.iter().find(|line| line.text == text).unwrap();
        assert_eq!(find("foo").highlight, None);
        assert_eq!(find("foobar").highlight, Some(DiffHighlight { start: 3, end: 6 }));
        assert_eq!(find("independiente").highlight, None);
    }

    #[test]
    fn parse_patch_contexto_meta_y_hunks_no_se_resaltan() {
        let lines = parse_patch("@@ -1 +1 @@\n mismo\n-viejo\n+nuevo\n");
        for line in lines.iter().filter(|line| {
            matches!(
                line.kind,
                DiffLineKind::Context | DiffLineKind::Meta | DiffLineKind::Hunk
            )
        }) {
            assert_eq!(line.highlight, None);
        }
    }

    #[test]
    fn parse_patch_mapea_lineas_con_numeracion() {
        let lines = parse_patch(PATCH);
        assert_eq!(
            lines[..4]
                .iter()
                .map(|line| line.kind)
                .collect::<Vec<_>>(),
            vec![
                DiffLineKind::Meta,
                DiffLineKind::Meta,
                DiffLineKind::Meta,
                DiffLineKind::Meta
            ]
        );
        assert_eq!(lines[4].kind, DiffLineKind::Hunk);
        assert_eq!(lines[4].old_line, None);
        assert_eq!(lines[4].new_line, None);
        assert_eq!(
            lines[5..],
            [
                DiffLine {
                    kind: DiffLineKind::Context,
                    text: "uno".into(),
                    old_line: Some(1),
                    new_line: Some(1),
                    highlight: None,
                },
                DiffLine {
                    kind: DiffLineKind::Delete,
                    text: "dos".into(),
                    old_line: Some(2),
                    new_line: None,
                    highlight: None,
                },
                DiffLine {
                    kind: DiffLineKind::Add,
                    text: "dos cambiado".into(),
                    old_line: None,
                    new_line: Some(2),
                    highlight: Some(DiffHighlight { start: 3, end: 12 }),
                },
                DiffLine {
                    kind: DiffLineKind::Context,
                    text: "tres".into(),
                    old_line: Some(3),
                    new_line: Some(3),
                    highlight: None,
                },
                DiffLine {
                    kind: DiffLineKind::Add,
                    text: "cuatro".into(),
                    old_line: None,
                    new_line: Some(4),
                    highlight: None,
                },
            ]
        );
    }

    #[test]
    fn parse_patch_acepta_hunks_sin_recuento_y_crlf() {
        let lines = parse_patch("@@ -10 +20 @@\r\n-viejo\r\n+nuevo\r\n");
        assert_eq!(
            lines,
            [
                DiffLine {
                    kind: DiffLineKind::Hunk,
                    text: "@@ -10 +20 @@".into(),
                    old_line: None,
                    new_line: None,
                    highlight: None,
                },
                DiffLine {
                    kind: DiffLineKind::Delete,
                    text: "viejo".into(),
                    old_line: Some(10),
                    new_line: None,
                    highlight: Some(DiffHighlight { start: 0, end: 4 }),
                },
                DiffLine {
                    kind: DiffLineKind::Add,
                    text: "nuevo".into(),
                    old_line: None,
                    new_line: Some(20),
                    highlight: Some(DiffHighlight { start: 0, end: 4 }),
                },
            ]
        );
    }

    #[test]
    fn parse_patch_vacio_no_inventa_lineas() {
        assert!(parse_patch("").is_empty());
    }

    #[test]
    fn parse_patch_reinicia_numeracion_en_cada_hunk() {
        let lines = parse_patch(
            "--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-uno\n+UNO\n@@ -10,2 +10,2 @@\n-diez\n+ DIEZ\n once\n",
        );
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.kind == DiffLineKind::Hunk)
                .count(),
            2
        );
        assert!(lines.contains(&DiffLine {
            kind: DiffLineKind::Delete,
            text: "diez".into(),
            old_line: Some(10),
            new_line: None,
            highlight: None,
        }));
        assert!(lines.contains(&DiffLine {
            kind: DiffLineKind::Context,
            text: "once".into(),
            old_line: Some(11),
            new_line: Some(11),
            highlight: None,
        }));
    }

    #[test]
    fn parse_patch_vuelve_a_metadatos_al_empezar_otro_fichero() {
        let lines = parse_patch(
            "diff --git a/a b/a\n@@ -1 +1 @@\n-uno\n+UNO\ndiff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1 +1 @@\n-dos\n+DOS\n",
        );
        assert_eq!(lines[4].kind, DiffLineKind::Meta);
        assert_eq!(lines[4].text, "diff --git a/b b/b");
        assert_eq!(lines[5].kind, DiffLineKind::Meta);
        assert_eq!(lines[5].text, "--- a/b");
        assert_eq!(lines[7].kind, DiffLineKind::Hunk);
    }

    #[test]
    fn parse_patch_lo_que_no_es_diff_queda_como_metadato() {
        assert_eq!(
            parse_patch("texto suelto"),
            [DiffLine {
                kind: DiffLineKind::Meta,
                text: "texto suelto".into(),
                old_line: None,
                new_line: None,
                highlight: None,
            }]
        );
    }

    #[test]
    fn parse_patch_linea_vacia_en_hunk_es_contexto() {
        let lines = parse_patch("@@ -1,2 +1,2 @@\n-uno\n+UNO\n\n");
        assert!(lines
            .iter()
            .any(|line| line.kind == DiffLineKind::Context && line.text.is_empty()));
    }

    #[test]
    fn sort_file_entries_directorios_antes_que_ficheros() {
        let sorted = sort_file_entries(&[
            FileTreeEntry {
                path: "zeta.txt".into(),
                kind: FileEntryType::File,
            },
            FileTreeEntry {
                path: "src/".into(),
                kind: FileEntryType::Directory,
            },
            FileTreeEntry {
                path: "Alfa.txt".into(),
                kind: FileEntryType::File,
            },
            FileTreeEntry {
                path: "docs/".into(),
                kind: FileEntryType::Directory,
            },
        ]);
        assert_eq!(
            sorted.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(),
            vec!["docs/", "src/", "Alfa.txt", "zeta.txt"]
        );
    }

    #[test]
    fn decode_file_content_texto_utf8() {
        let bytes = "hola\nmundo\n".as_bytes();
        assert_eq!(
            decode_file_content(Some(FilePayload::Bytes(bytes)), FILE_CONTENT_LIMIT),
            FileContent {
                kind: FileContentKind::Text,
                text: "hola\nmundo\n".into(),
                bytes: bytes.len(),
                truncated: false,
            }
        );
        assert_eq!(
            decode_file_content(Some(FilePayload::Text("hola\nmundo\n")), FILE_CONTENT_LIMIT),
            FileContent {
                kind: FileContentKind::Text,
                text: "hola\nmundo\n".into(),
                bytes: bytes.len(),
                truncated: false,
            }
        );
    }

    #[test]
    fn decode_file_content_marca_binario_con_nulos() {
        let bytes = [1u8, 0, 2];
        assert_eq!(
            decode_file_content(Some(FilePayload::Bytes(&bytes)), FILE_CONTENT_LIMIT),
            FileContent {
                kind: FileContentKind::Binary,
                text: String::new(),
                bytes: 3,
                truncated: false,
            }
        );
    }

    #[test]
    fn decode_file_content_corta_por_limite() {
        let bytes = b"abcdef";
        assert_eq!(
            decode_file_content(Some(FilePayload::Bytes(bytes)), 4),
            FileContent {
                kind: FileContentKind::Text,
                text: "abcd".into(),
                bytes: 6,
                truncated: true,
            }
        );
    }

    #[test]
    fn decode_file_content_tolera_payload_nulo() {
        assert_eq!(
            decode_file_content(None, FILE_CONTENT_LIMIT),
            FileContent {
                kind: FileContentKind::Binary,
                text: String::new(),
                bytes: 0,
                truncated: false,
            }
        );
    }

    #[test]
    fn is_turn_end_event_reconoce_fin_de_turno() {
        assert!(is_turn_end_event("session.idle"));
        assert!(is_turn_end_event("session.execution.succeeded"));
        assert!(is_turn_end_event("session.execution.failed"));
        assert!(is_turn_end_event("session.execution.interrupted"));
        assert!(!is_turn_end_event("session.text.delta"));
    }
}
