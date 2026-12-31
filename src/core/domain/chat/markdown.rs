//! Parser de Markdown básico para el chat, portado del renderer de
//! `OpenConfApp/src/presentation/components/Markdown.tsx`.
//!
//! No conoce Slint ni HTTP: devuelve bloques y spans con estilos para que la
//! UI los pinte con sus propios widgets. Cubre párrafos, encabezados, listas,
//! citas, reglas, tablas, bloques de código y formato inline (énfasis, código
//! inline y enlaces seguros).

use std::sync::OnceLock;

use regex::Regex;

use crate::core::domain::shared::url::safe_external_url;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InlineSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// Solo presente si el enlace pasó la validación de esquemas seguros.
    pub link: Option<String>,
}

impl InlineSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    Paragraph(Vec<InlineSpan>),
    Heading {
        level: u8,
        spans: Vec<InlineSpan>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<InlineSpan>>,
    },
    Code {
        language: String,
        code: String,
    },
    Quote(Vec<InlineSpan>),
    Rule,
    Table {
        head: Vec<Vec<InlineSpan>>,
        rows: Vec<Vec<Vec<InlineSpan>>>,
    },
}

fn inline_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(
            r"(`[^`]+`|\*\*[^*]+\*\*|__[^_]+__|\*[^*\n]+\*|\[[^\]]+\]\([^)\s]+\))",
        )
        .expect("regex inline válida")
    })
}

fn push_span(out: &mut Vec<InlineSpan>, span: InlineSpan) {
    if span.text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.bold == span.bold
        && last.italic == span.italic
        && last.code == span.code
        && last.link == span.link
    {
        last.text.push_str(&span.text);
        return;
    }
    out.push(span);
}

fn parse_inline_into(
    text: &str,
    bold: bool,
    italic: bool,
    link: Option<&str>,
    out: &mut Vec<InlineSpan>,
) {
    let mut last = 0;
    for found in inline_pattern().find_iter(text) {
        if found.start() > last {
            push_span(
                out,
                InlineSpan {
                    text: text[last..found.start()].to_string(),
                    bold,
                    italic,
                    code: false,
                    link: link.map(str::to_string),
                },
            );
        }
        let token = found.as_str();
        if token.starts_with('`') {
            push_span(
                out,
                InlineSpan {
                    text: token[1..token.len() - 1].to_string(),
                    bold,
                    italic,
                    code: true,
                    link: link.map(str::to_string),
                },
            );
        } else if token.starts_with("**") || token.starts_with("__") {
            parse_inline_into(&token[2..token.len() - 2], true, italic, link, out);
        } else if token.starts_with('*') {
            parse_inline_into(&token[1..token.len() - 1], bold, true, link, out);
        } else if let Some(inner) = token
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(')'))
            && let Some((label, url)) = inner.split_once("](")
        {
            match safe_external_url(Some(url)) {
                Some(safe) => parse_inline_into(label, bold, italic, Some(&safe), out),
                None => parse_inline_into(label, bold, italic, link, out),
            }
        } else {
            push_span(
                out,
                InlineSpan {
                    text: token.to_string(),
                    bold,
                    italic,
                    code: false,
                    link: link.map(str::to_string),
                },
            );
        }
        last = found.end();
    }
    if last < text.len() {
        push_span(
            out,
            InlineSpan {
                text: text[last..].to_string(),
                bold,
                italic,
                code: false,
                link: link.map(str::to_string),
            },
        );
    }
}

/// Convierte el texto inline de un bloque en spans con estilos.
pub fn parse_inline(text: &str) -> Vec<InlineSpan> {
    let mut out = Vec::new();
    parse_inline_into(text, false, false, None, &mut out);
    out
}

fn fence_language(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("```")?;
    Some(rest.trim().to_string())
}

fn is_fence_close(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((hashes as u8, rest.trim()))
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    if !matches!(first, '-' | '*' | '_') {
        return false;
    }
    let count = trimmed.chars().count();
    count >= 3 && trimmed.chars().all(|ch| ch == first)
}

fn is_bullet(line: &str) -> bool {
    let trimmed = line.trim_start();
    let mut chars = trimmed.chars();
    matches!(chars.next(), Some('-' | '*' | '+'))
        && chars.next().is_some_and(char::is_whitespace)
}

fn strip_bullet(line: &str) -> String {
    let trimmed = line.trim_start();
    let rest = &trimmed[1..];
    rest.trim_start().trim().to_string()
}

fn is_ordered(line: &str) -> bool {
    ordered_parts(line).is_some()
}

fn ordered_parts(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start();
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = &trimmed[digits..];
    let mut chars = rest.chars();
    if !matches!(chars.next(), Some('.' | ')')) {
        return None;
    }
    let after = chars.as_str();
    if !after.starts_with(char::is_whitespace) {
        return None;
    }
    Some((digits + 1, after.trim_start().trim().to_string()))
}

fn strip_quote(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest).to_string())
}

fn is_quote(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

fn split_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let trimmed = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let trimmed = trimmed.strip_suffix('|').unwrap_or(trimmed);
    trimmed.split('|').map(|cell| cell.trim().to_string()).collect()
}

fn is_table_separator(line: &str) -> bool {
    if !line.contains('|') {
        return false;
    }
    let cells = split_row(line);
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let cell = cell.as_str();
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            cell.len() >= 3 && cell.chars().all(|ch| ch == '-')
        })
}

fn starts_block(lines: &[String], index: usize) -> bool {
    let line = &lines[index];
    if line.trim().is_empty() {
        return true;
    }
    if fence_language(line).is_some()
        || heading(line).is_some()
        || is_rule(line)
        || is_bullet(line)
        || is_ordered(line)
        || is_quote(line)
    {
        return true;
    }
    line.contains('|') && index + 1 < lines.len() && is_table_separator(&lines[index + 1])
}

/// Parsea un documento Markdown en bloques listos para pintar.
pub fn parse_markdown(source: &str) -> Vec<MarkdownBlock> {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
    let mut blocks = Vec::new();
    let mut index = 0;

    while index < lines.len() {
        let line = &lines[index];
        if line.trim().is_empty() {
            index += 1;
            continue;
        }

        if let Some(language) = fence_language(line) {
            let mut code = Vec::new();
            index += 1;
            while index < lines.len() && !is_fence_close(&lines[index]) {
                code.push(lines[index].as_str());
                index += 1;
            }
            if index < lines.len() {
                index += 1;
            }
            blocks.push(MarkdownBlock::Code {
                language,
                code: code.join("\n"),
            });
            continue;
        }

        if let Some((level, text)) = heading(line) {
            blocks.push(MarkdownBlock::Heading {
                level,
                spans: parse_inline(text),
            });
            index += 1;
            continue;
        }

        if is_rule(line) {
            blocks.push(MarkdownBlock::Rule);
            index += 1;
            continue;
        }

        if is_bullet(line) || is_ordered(line) {
            let ordered = is_ordered(line);
            let mut items = Vec::new();
            while index < lines.len()
                && (if ordered {
                    is_ordered(&lines[index])
                } else {
                    is_bullet(&lines[index])
                })
            {
                let text = if ordered {
                    ordered_parts(&lines[index])
                        .map(|(_, text)| text)
                        .unwrap_or_default()
                } else {
                    strip_bullet(&lines[index])
                };
                items.push(parse_inline(&text));
                index += 1;
            }
            blocks.push(MarkdownBlock::List { ordered, items });
            continue;
        }

        if is_quote(line) {
            let mut quoted = Vec::new();
            while index < lines.len()
                && let Some(text) = strip_quote(&lines[index])
            {
                quoted.push(text);
                index += 1;
            }
            blocks.push(MarkdownBlock::Quote(parse_inline(&quoted.join("\n"))));
            continue;
        }

        if line.contains('|')
            && index + 1 < lines.len()
            && is_table_separator(&lines[index + 1])
        {
            let head = split_row(line)
                .iter()
                .map(|cell| parse_inline(cell))
                .collect::<Vec<_>>();
            let mut rows = Vec::new();
            index += 2;
            while index < lines.len() && lines[index].contains('|') && !lines[index].trim().is_empty()
            {
                rows.push(
                    split_row(&lines[index])
                        .iter()
                        .map(|cell| parse_inline(cell))
                        .collect::<Vec<_>>(),
                );
                index += 1;
            }
            blocks.push(MarkdownBlock::Table { head, rows });
            continue;
        }

        let mut paragraph = Vec::new();
        while index < lines.len()
            && !lines[index].trim().is_empty()
            && !(!paragraph.is_empty() && starts_block(&lines, index))
        {
            paragraph.push(lines[index].as_str());
            index += 1;
        }
        blocks.push(MarkdownBlock::Paragraph(parse_inline(&paragraph.join("\n"))));
    }

    blocks
}

/// Texto plano de una lista de spans (sin marcado), útil para tests y
/// búsquedas.
pub fn plain_text(spans: &[InlineSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph_text(source: &str) -> String {
        match parse_markdown(source).as_slice() {
            [MarkdownBlock::Paragraph(spans)] => plain_text(spans),
            other => panic!("se esperaba un párrafo, llegó {other:?}"),
        }
    }

    #[test]
    fn parrafo_simple_y_crlf() {
        assert_eq!(paragraph_text("hola mundo"), "hola mundo");
        assert_eq!(paragraph_text("primera\nsegunda"), "primera\nsegunda");
        assert_eq!(paragraph_text("primera\r\nsegunda"), "primera\nsegunda");
        assert_eq!(paragraph_text("primera\rsegunda"), "primera\nsegunda");
    }

    #[test]
    fn encabezados_h1_a_h6() {
        let blocks = parse_markdown("# Uno\n## Dos\n### Tres\n#### Cuatro\n##### Cinco\n###### Seis");
        let levels: Vec<(u8, String)> = blocks
            .iter()
            .map(|block| match block {
                MarkdownBlock::Heading { level, spans } => (*level, plain_text(spans)),
                other => panic!("no es encabezado: {other:?}"),
            })
            .collect();
        assert_eq!(
            levels,
            vec![
                (1, "Uno".to_string()),
                (2, "Dos".to_string()),
                (3, "Tres".to_string()),
                (4, "Cuatro".to_string()),
                (5, "Cinco".to_string()),
                (6, "Seis".to_string()),
            ]
        );
        // Siete almohadillas no es encabezado.
        assert!(matches!(
            parse_markdown("####### Siete").as_slice(),
            [MarkdownBlock::Paragraph(_)]
        ));
        // Sin espacio tras las almohadillas tampoco.
        assert!(matches!(
            parse_markdown("#sin").as_slice(),
            [MarkdownBlock::Paragraph(_)]
        ));
    }

    #[test]
    fn encabezado_corta_el_parrafo_anterior() {
        let blocks = parse_markdown("texto suelto\n# Título");
        assert_eq!(blocks.len(), 2);
        assert_eq!(plain_text(match &blocks[0] {
            MarkdownBlock::Paragraph(spans) => spans,
            _ => panic!(),
        }), "texto suelto");
        assert!(matches!(
            &blocks[1],
            MarkdownBlock::Heading { level: 1, spans } if plain_text(spans) == "Título"
        ));
    }

    #[test]
    fn listas_viñetas_y_numeradas() {
        let blocks = parse_markdown("- a\n* b\n+ c");
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            MarkdownBlock::List { ordered, items } => {
                assert!(!ordered);
                let texts: Vec<String> = items.iter().map(|item| plain_text(item)).collect();
                assert_eq!(texts, vec!["a", "b", "c"]);
            }
            other => panic!("{other:?}"),
        }

        for source in ["1. a\n2. b", "1) a\n2) b"] {
            let blocks = parse_markdown(source);
            match &blocks[0] {
                MarkdownBlock::List { ordered, items } => {
                    assert!(ordered);
                    let texts: Vec<String> = items.iter().map(|item| plain_text(item)).collect();
                    assert_eq!(texts, vec!["a", "b"]);
                }
                other => panic!("{other:?}"),
            }
        }

        // Inline dentro de items.
        let blocks = parse_markdown("- **a**\n- `b`");
        match &blocks[0] {
            MarkdownBlock::List { items, .. } => {
                assert!(items[0][0].bold);
                assert_eq!(items[0][0].text, "a");
                assert!(items[1][0].code);
                assert_eq!(items[1][0].text, "b");
            }
            other => panic!("{other:?}"),
        }

        // Un item sin espacio tras el marcador no es lista.
        assert!(matches!(
            parse_markdown("-no es lista").as_slice(),
            [MarkdownBlock::Paragraph(_)]
        ));
    }

    #[test]
    fn bloque_de_codigo_con_lenguaje_sin_parseo_inline() {
        let blocks = parse_markdown("```ts\nconst x = **1**;\n```");
        let MarkdownBlock::Code { language, code } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(language, "ts");
        assert_eq!(code, "const x = **1**;");
    }

    #[test]
    fn fence_sin_cerrar_consume_hasta_el_final() {
        let blocks = parse_markdown("```\nlinea1\nlinea2");
        let MarkdownBlock::Code { language, code } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(language, "");
        assert_eq!(code, "linea1\nlinea2");
        assert_eq!(blocks.len(), 1);
    }

    #[test]
    fn cita_y_regla_horizontal() {
        let blocks = parse_markdown("> citado\n> segunda");
        let MarkdownBlock::Quote(spans) = &blocks[0] else {
            panic!("{blocks:?}");
        };
        assert_eq!(plain_text(spans), "citado\nsegunda");

        for rule in ["---", "***", "___"] {
            let blocks = parse_markdown(rule);
            assert_eq!(blocks, vec![MarkdownBlock::Rule]);
        }
    }

    #[test]
    fn tabla_con_cabecera_filas_y_celdas_ausentes() {
        let blocks = parse_markdown("| a | b |\n|:---|---:|\n| 1 | 2 |\n| 3 |");
        let MarkdownBlock::Table { head, rows } = &blocks[0] else {
            panic!("{blocks:?}");
        };
        let headers: Vec<String> = head.iter().map(|cell| plain_text(cell)).collect();
        assert_eq!(headers, vec!["a", "b"]);
        let rows: Vec<Vec<String>> = rows
            .iter()
            .map(|row| row.iter().map(|cell| plain_text(cell)).collect())
            .collect();
        assert_eq!(rows, vec![vec!["1", "2"], vec!["3"]]);
        // Sin separador válido es un párrafo normal.
        assert!(matches!(
            parse_markdown("| a | b |\n| x | y |").as_slice(),
            [MarkdownBlock::Paragraph(_)]
        ));
    }

    #[test]
    fn texto_vacio_o_blanco_no_genera_bloques() {
        assert!(parse_markdown("").is_empty());
        assert!(parse_markdown("  \n\t\n").is_empty());
    }

    #[test]
    fn inline_negrita_cursiva_codigo_y_enlaces() {
        let spans = parse_inline("**bold** y __otro__ y *em*");
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(spans.iter().any(|s| s.bold && s.text == "otro"));
        assert!(spans.iter().any(|s| s.italic && !s.bold && s.text == "em"));
        // Los marcadores no quedan en el texto plano.
        assert_eq!(plain_text(&spans), "bold y otro y em");

        let spans = parse_inline("usa `pnpm test` ya");
        assert!(spans.iter().any(|s| s.code && s.text == "pnpm test"));
        assert_eq!(plain_text(&spans), "usa pnpm test ya");

        let spans = parse_inline("**hola `mundo`**");
        assert_eq!(spans.len(), 2);
        assert!(spans[0].bold && spans[0].text == "hola ");
        assert!(spans[1].bold && spans[1].code && spans[1].text == "mundo");

        let spans = parse_inline("[docs](https://example.com)");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].text, "docs");
        assert_eq!(spans[0].link.as_deref(), Some("https://example.com"));

        let spans = parse_inline("[pulsa](javascript:foo)");
        assert_eq!(plain_text(&spans), "pulsa");
        assert!(spans.iter().all(|span| span.link.is_none()));

        // Con paréntesis dentro de la URL el patrón simple deja el cierre
        // como texto plano (igual que el renderer original).
        let spans = parse_inline("[pulsa](javascript:alert(1))");
        assert_eq!(plain_text(&spans), "pulsa)");
        assert!(spans.iter().all(|span| span.link.is_none()));
    }

    #[test]
    fn inline_casos_limite() {
        // Marcadores sin cerrar quedan como texto literal.
        for source in ["**sin cerrar", "*tampoco", "`sin backtick", "[sin](enlace"] {
            let spans = parse_inline(source);
            assert_eq!(plain_text(&spans), source);
            assert!(spans.iter().all(|span| !span.bold && !span.italic && !span.code && span.link.is_none()));
        }
        // El código inline no se parsea por dentro.
        let spans = parse_inline("`**no negrita**`");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].code);
        assert_eq!(spans[0].text, "**no negrita**");
        // Varios marcadores y unicode.
        let spans = parse_inline("hola **ñandú** *🦀*");
        assert_eq!(plain_text(&spans), "hola ñandú 🦀");
        assert!(spans.iter().any(|s| s.bold && s.text == "ñandú"));
        assert!(spans.iter().any(|s| s.italic && s.text == "🦀"));
        // Enlace con énfasis dentro.
        let spans = parse_inline("[**doc**](https://example.com)");
        assert_eq!(spans.len(), 1);
        assert!(spans[0].bold);
        assert_eq!(spans[0].link.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn documento_mixto_conserva_el_orden() {
        let blocks = parse_markdown("# Título\n\npárrafo\n\n- item\n\n```\ncode\n```");
        assert_eq!(blocks.len(), 4);
        assert!(matches!(blocks[0], MarkdownBlock::Heading { level: 1, .. }));
        assert!(matches!(blocks[1], MarkdownBlock::Paragraph(_)));
        assert!(matches!(blocks[2], MarkdownBlock::List { .. }));
        assert!(matches!(blocks[3], MarkdownBlock::Code { .. }));
    }
}
