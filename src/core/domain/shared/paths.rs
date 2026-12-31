//! Utilidades de rutas y slugs, portadas de `domain/shared/paths.ts`.

/// Último segmento de una ruta (nombre de carpeta).
pub fn folder_name(path: &str) -> String {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .last()
        .unwrap_or(path)
        .to_string()
}

/// Retira acentos/diacríticos latinos comunes y marcas combinantes.
pub(crate) fn strip_diacritics(ch: char) -> Option<char> {
    let mapped = match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => Some('a'),
        'Á' | 'À' | 'Ä' | 'Â' | 'Ã' | 'Å' | 'Ā' | 'Ă' | 'Ą' => Some('A'),
        'é' | 'è' | 'ë' | 'ê' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => Some('e'),
        'É' | 'È' | 'Ë' | 'Ê' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => Some('E'),
        'í' | 'ì' | 'ï' | 'î' | 'ī' | 'ĭ' | 'į' | 'ı' => Some('i'),
        'Í' | 'Ì' | 'Ï' | 'Î' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => Some('I'),
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'ō' | 'ŏ' | 'ő' => Some('o'),
        'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => Some('O'),
        'ú' | 'ù' | 'ü' | 'û' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => Some('u'),
        'Ú' | 'Ù' | 'Ü' | 'Û' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => Some('u'),
        'ñ' => Some('n'),
        'Ñ' => Some('N'),
        'ç' => Some('c'),
        'Ç' => Some('C'),
        'ý' | 'ÿ' => Some('y'),
        'Ý' | 'Ÿ' => Some('Y'),
        'ß' => Some('s'),
        '\u{0300}'..='\u{036f}' => None,
        other => Some(other),
    };
    mapped
}

/// Identificador estable a partir de un nombre (sin acentos, minúsculas, guiones).
pub fn slugify(name: &str) -> String {
    let decomposed: String = name.chars().filter_map(strip_diacritics).collect();
    let mut slug = String::new();
    let mut pending_dash = false;
    for ch in decomposed.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(ch);
        } else {
            pending_dash = true;
        }
    }
    slug
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_name_last_segment() {
        assert_eq!(folder_name("/home/user/proyecto"), "proyecto");
        assert_eq!(folder_name("/home/user/proyecto/"), "proyecto");
        assert_eq!(folder_name("proyecto"), "proyecto");
        assert_eq!(folder_name(""), "");
    }

    #[test]
    fn slugify_basic_normalization() {
        assert_eq!(slugify("Mi Workspace"), "mi-workspace");
        assert_eq!(slugify("  Hola!! Mundo??  "), "hola-mundo");
        assert_eq!(slugify("A/B_C"), "a-b-c");
    }

    #[test]
    fn slugify_strips_accents_and_symbols() {
        assert_eq!(slugify("Canción"), "cancion");
        assert_eq!(slugify("Árbol raro ✓"), "arbol-raro");
        assert_eq!(slugify(""), "");
        assert_eq!(slugify("!!!"), "");
    }
}
