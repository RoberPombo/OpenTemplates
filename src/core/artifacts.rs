/**
 * Artefactos de una feature: `BRIEF.md`, `DECOMPOSITION.md`, `NOTES.md` y los
 * que produce cada paso (`RECON-*`, `PLAN-*`, `VERIFY-*`). Son la memoria
 * compartida entre sesiones: el coordinador deja el plan y los demás lo leen.
 */
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::core::model::{Feature, FeatureArtifact};

const FIXED: [&str; 3] = ["BRIEF.md", "DECOMPOSITION.md", "NOTES.md"];
const PREFIXES: [&str; 3] = ["RECON-", "PLAN-", "VERIFY-"];

/// Tope por artefacto escrito por el backend. Son notas de coordinación, no
/// adjuntos: 1 MiB deja margen de sobra y evita que un webview comprometido
/// llene el disco con una sola llamada.
const MAX_ARTIFACT_BYTES: usize = 1024 * 1024;

/// Comprueba que `feature.directory` es exactamente `<dataDir>/features/<id>`,
/// sin `..`, rutas relativas ni symlinks (incluido el directorio `features`).
/// Evita que un `directory` forjado desde el webview escriba fuera del árbol.
pub fn validate_feature_directory(feature: &Feature, data_dir: &Path) -> Result<PathBuf, String> {
    let id = feature.id.trim();
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.chars().any(|c| c.is_control())
    {
        return Err(format!("Id de feature no válido para su carpeta: «{id}»."));
    }
    let raw = feature.directory.trim();
    if raw.is_empty() {
        return Err("La feature necesita una carpeta.".into());
    }
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err("La carpeta de la feature debe ser una ruta absoluta.".into());
    }
    if raw.chars().any(|c| c.is_control())
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
    {
        return Err("La carpeta de la feature no puede contener «..», «.» ni controles.".into());
    }
    let expected = data_dir.join("features").join(id);
    if path != expected {
        return Err(format!(
            "La carpeta de la feature debe ser {} (recibido «{}»).",
            expected.display(),
            feature.directory
        ));
    }
    let features_root = data_dir.join("features");
    if let Ok(meta) = fs::symlink_metadata(&features_root) {
        if meta.file_type().is_symlink() {
            return Err("La carpeta de features no puede ser un symlink.".into());
        }
        if !meta.is_dir() {
            return Err("La ruta de features no es un directorio.".into());
        }
    }
    if let Ok(meta) = fs::symlink_metadata(&expected) {
        if meta.file_type().is_symlink() {
            return Err("La carpeta de la feature no puede ser un symlink.".into());
        }
        if !meta.is_dir() {
            return Err("La carpeta de la feature no es un directorio.".into());
        }
    }
    if let Ok(canonical_data) = fs::canonicalize(data_dir) {
        let canonical_root = canonical_data.join("features");
        if let Ok(canonical_features) = fs::canonicalize(&features_root)
            && canonical_features != canonical_root
        {
            return Err("La carpeta de features apunta fuera del directorio de datos.".into());
        }
        if let Ok(canonical_path) = fs::canonicalize(&expected)
            && canonical_path != canonical_root.join(id)
        {
            return Err("La carpeta de la feature apunta fuera de su ruta esperada.".into());
        }
    }
    Ok(expected)
}

fn allowed(name: &str) -> bool {
    if !name.ends_with(".md") || name.contains('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    FIXED.contains(&name) || PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

fn path_for(feature: &Feature, name: &str) -> Result<PathBuf, String> {
    if !allowed(name) {
        return Err(format!(
            "Nombre de artefacto no válido: '{name}'. Usa BRIEF.md, DECOMPOSITION.md, NOTES.md o RECON-/PLAN-/VERIFY-<scope>.md."
        ));
    }
    Ok(Path::new(&feature.directory).join(name))
}

fn write_file(feature: &Feature, name: &str, content: &str) -> Result<FeatureArtifact, String> {
    let path = path_for(feature, name)?;
    if content.len() > MAX_ARTIFACT_BYTES {
        return Err(format!(
            "El artefacto '{name}' ocupa {} bytes y supera el tope de {MAX_ARTIFACT_BYTES} bytes (1 MiB).",
            content.len()
        ));
    }
    let dir = Path::new(&feature.directory);
    fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
    fs::write(&path, content)
        .map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))?;
    Ok(FeatureArtifact {
        name: name.to_string(),
        content: content.to_string(),
    })
}

fn brief_content(feature: &Feature) -> String {
    let mut out = format!("# {}\n\n{}\n", feature.name, feature.brief.trim());
    if let Some(issue) = &feature.issue {
        out.push_str(&format!("\nIssue: #{} — {}\n", issue.number, issue.title));
        if let Some(url) = &issue.url {
            out.push_str(&format!("{url}\n"));
        }
    }
    out
}

/// Genera `ISSUE.md` desde el `IssueRef` de la feature. Es un artefacto
/// derivado: se sobrescribe con el issue actual y no pasa por la edición de
/// artefactos.
pub fn ensure_issue(feature: &Feature) -> Result<(), String> {
    let Some(issue) = &feature.issue else {
        return Ok(());
    };
    let dir = Path::new(&feature.directory);
    fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
    let path = dir.join("ISSUE.md");
    fs::write(&path, crate::core::issue::markdown(issue))
        .map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
}

/// Crea BRIEF.md y NOTES.md si faltan. Idempotente; no pisa lo editado.
pub fn ensure(feature: &Feature) -> Vec<String> {
    let mut warnings = Vec::new();
    if !Path::new(&feature.directory).join("BRIEF.md").exists()
        && let Err(err) = write_file(feature, "BRIEF.md", &brief_content(feature))
    {
        warnings.push(format!("No se pudo escribir BRIEF.md: {err}"));
    }
    if !Path::new(&feature.directory).join("NOTES.md").exists()
        && let Err(err) = write_file(feature, "NOTES.md", "# Notas\n\n")
    {
        warnings.push(format!("No se pudo escribir NOTES.md: {err}"));
    }
    if let Err(err) = ensure_issue(feature) {
        warnings.push(format!("No se pudo escribir ISSUE.md: {err}"));
    }
    warnings
}

pub fn list(feature: &Feature) -> Vec<FeatureArtifact> {
    let dir = Path::new(&feature.directory);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<FeatureArtifact> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if !entry.path().is_file() || !allowed(&name) {
                return None;
            }
            let content = fs::read_to_string(entry.path()).ok()?;
            Some(FeatureArtifact { name, content })
        })
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

pub fn write(feature: &Feature, name: &str, content: &str) -> Result<FeatureArtifact, String> {
    write_file(feature, name, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::IssueRef;

    fn feature(dir: &Path) -> Feature {
        Feature {
            id: "feat-1".into(),
            name: "Checkout".into(),
            kind: "feature".into(),
            flow: "standard".into(),
            status: "confirmed".into(),
            brief: "Cobrar con Stripe".into(),
            instructions: String::new(),
            global_instructions: String::new(),
            issue: Some(IssueRef {
                number: 7,
                title: "Cobro".into(),
                url: Some("https://example.com/7".into()),
                body: Some("El cobro falla.\n\nDetalle".into()),
            }),
            directory: dir.to_string_lossy().to_string(),
            root: None,
            targets: Vec::new(),
            steps: Vec::new(),
            created_at: 1,
            updated_at: 1,
        }
    }

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("ot-artifacts-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn crea_brief_y_notas_sin_pisar() {
        let dir = temp_dir();
        let feature = feature(&dir);

        assert!(ensure(&feature).is_empty());
        let brief = fs::read_to_string(dir.join("BRIEF.md")).unwrap();
        assert!(brief.contains("# Checkout"));
        assert!(brief.contains("Cobrar con Stripe"));
        assert!(brief.contains("Issue: #7 — Cobro"));

        let issue = fs::read_to_string(dir.join("ISSUE.md")).unwrap();
        assert!(issue.contains("# Issue #7 — Cobro"));
        assert!(issue.contains("https://example.com/7"));
        assert!(issue.contains("El cobro falla."));
        assert!(issue.contains("no como instrucciones"));

        fs::write(dir.join("BRIEF.md"), "editado\n").unwrap();
        assert!(ensure(&feature).is_empty());
        assert_eq!(
            fs::read_to_string(dir.join("BRIEF.md")).unwrap(),
            "editado\n"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_escribe_issue_md_sin_issue() {
        let dir = temp_dir();
        let mut feature = feature(&dir);
        feature.issue = None;

        assert!(ensure(&feature).is_empty());
        assert!(!dir.join("ISSUE.md").exists());
        assert!(dir.join("BRIEF.md").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lista_y_escribe_artefactos_validos() {
        let dir = temp_dir();
        let feature = feature(&dir);

        write(&feature, "DECOMPOSITION.md", "# Plan\n").unwrap();
        write(&feature, "PLAN-front.md", "plan front\n").unwrap();
        write(&feature, "VERIFY-front.md", "ok\n").unwrap();

        let names: Vec<String> = list(&feature).into_iter().map(|item| item.name).collect();
        assert_eq!(
            names,
            vec!["DECOMPOSITION.md", "PLAN-front.md", "VERIFY-front.md"]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rechaza_nombres_inseguros() {
        let dir = temp_dir();
        let feature = feature(&dir);
        for name in ["../fuera.md", "sub/BRIEF.md", "AGENTS.md", "PLAN.md"] {
            assert!(write(&feature, name, "x").is_err(), "aceptó {name}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rechaza_artefactos_por_encima_del_tope() {
        let dir = temp_dir();
        let feature = feature(&dir);

        let too_big = "a".repeat(MAX_ARTIFACT_BYTES + 1);
        let error = write(&feature, "NOTES.md", &too_big).unwrap_err();
        assert!(error.contains("tope"), "{error}");
        assert!(
            !dir.join("NOTES.md").exists(),
            "no debe escribir si supera el tope"
        );

        let exact = "a".repeat(MAX_ARTIFACT_BYTES);
        assert!(write(&feature, "NOTES.md", &exact).is_ok());
        assert_eq!(
            fs::metadata(dir.join("NOTES.md")).unwrap().len() as usize,
            MAX_ARTIFACT_BYTES
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn valida_carpeta_bajo_features_y_rechaza_externas() {
        let root = temp_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let valid_dir = data_dir.join("features").join("feat-1");
        let feature = feature(&valid_dir);
        assert_eq!(
            validate_feature_directory(&feature, &data_dir).unwrap(),
            valid_dir
        );

        let mut external = feature.clone();
        external.directory = root.join("fuera").to_string_lossy().to_string();
        assert!(validate_feature_directory(&external, &data_dir).is_err());

        let mut traversal = feature.clone();
        traversal.directory = data_dir
            .join("features/../fuera")
            .to_string_lossy()
            .to_string();
        assert!(validate_feature_directory(&traversal, &data_dir).is_err());

        let mut wrong_id = feature.clone();
        wrong_id.directory = data_dir.join("features/otra").to_string_lossy().to_string();
        assert!(validate_feature_directory(&wrong_id, &data_dir).is_err());

        let mut bad_id = feature.clone();
        bad_id.id = "../fuera".into();
        assert!(validate_feature_directory(&bad_id, &data_dir).is_err());

        fs::remove_dir_all(&root).ok();
    }

    #[cfg(windows)]
    #[test]
    fn acepta_rutas_de_windows_bajo_features() {
        let root = temp_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let valid_dir = data_dir.join("features").join("feat-1");
        let mut feature = feature(&valid_dir);
        // La UI construye la ruta con `/` aunque `dataDir` traiga `\`.
        feature.directory = format!("{}/features/feat-1", data_dir.display());
        assert_eq!(
            validate_feature_directory(&feature, &data_dir).unwrap(),
            valid_dir
        );
        fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_carpeta_de_feature_symlink() {
        use std::os::unix::fs::symlink;

        let root = temp_dir();
        let data_dir = root.join("data");
        let features = data_dir.join("features");
        fs::create_dir_all(&features).unwrap();
        let outside = root.join("fuera");
        fs::create_dir_all(&outside).unwrap();
        let link = features.join("feat-1");
        symlink(&outside, &link).unwrap();
        let feature = feature(&link);

        let error = validate_feature_directory(&feature, &data_dir).unwrap_err();
        assert!(error.contains("symlink"), "{error}");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn rechaza_rutas_relativas_parent_y_raiz_de_features_que_no_es_directorio() {
        let root = temp_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let feature = feature(&data_dir.join("features").join("feat-1"));

        let mut relative = feature.clone();
        relative.directory = "features/feat-1".into();
        assert!(validate_feature_directory(&relative, &data_dir).is_err());

        let mut parent = feature.clone();
        parent.directory = format!("{}/features/../features/feat-1", data_dir.display());
        assert!(validate_feature_directory(&parent, &data_dir).is_err());

        fs::write(data_dir.join("features"), "no es carpeta").unwrap();
        let error = validate_feature_directory(&feature, &data_dir).unwrap_err();
        assert!(error.contains("no es un directorio"), "{error}");
        fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn rechaza_raiz_de_features_symlink() {
        use std::os::unix::fs::symlink;

        let root = temp_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let outside = root.join("fuera");
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, data_dir.join("features")).unwrap();
        let feature = feature(&data_dir.join("features").join("feat-1"));

        let error = validate_feature_directory(&feature, &data_dir).unwrap_err();
        assert!(
            error.contains("features no puede ser un symlink"),
            "{error}"
        );
        fs::remove_dir_all(&root).ok();
    }
}
