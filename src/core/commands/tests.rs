use super::features::{delete_feature_inner, save_feature_inner, write_feature_artifact_inner};
use super::lifecycle::repair_workspace_inner;
use super::session_files::{
    SESSION_FILE_MAX_BYTES, SessionFileFormat, begin_session_file, read_session_file,
    resolve_session_file, write_session_file,
};
use crate::core::git;
use crate::core::model::{Feature, Repo, Workspace, WorkspaceMode};
use crate::core::profiles;
use crate::core::state::{AppState, SessionFileMode};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "opentemplates-sesion-{label}-{}",
        uuid::Uuid::new_v4()
    ))
}

fn session_state(label: &str) -> AppState {
    AppState::load(temp_dir(label))
}

#[test]
fn merge_role_keeps_the_worktree_base_and_adds_agents() {
    use crate::core::model::{AgentFilter, AssetRef, ProfileLock, SkillRef};
    use std::collections::BTreeMap;

    let mut base = ProfileLock {
        skills: vec![SkillRef {
            id: "testing".into(),
            path: "/base/skills/testing".into(),
        }],
        mcps: BTreeMap::from([(
            "postgres".to_string(),
            serde_json::json!({ "type": "remote", "url": "https://base" }),
        )]),
        agents: vec![AssetRef {
            id: "planner".into(),
            path: "/base/agents/planner.md".into(),
            source: "global".into(),
        }],
        agents_md: Some("base del worktree".into()),
        ..ProfileLock::default()
    };
    let role = ProfileLock {
        skills: vec![SkillRef {
            id: "otra".into(),
            path: "/rol/skills/otra".into(),
        }],
        mcps: BTreeMap::from([("redis".to_string(), serde_json::json!({}))]),
        agents: vec![AssetRef {
            id: "backend".into(),
            path: "/rol/agents/backend.md".into(),
            source: "profile".into(),
        }],
        agent_filters: BTreeMap::from([(
            "backend".to_string(),
            AgentFilter {
                skills: Some(vec!["testing".into()]),
                mcps: Some(vec!["postgres".into()]),
            },
        )]),
        ..ProfileLock::default()
    };

    profiles::merge_role_into_base(&mut base, &role);

    assert_eq!(base.skills.len(), 1, "la base no cambia");
    assert_eq!(base.skills[0].id, "testing");
    assert_eq!(
        base.mcps.keys().cloned().collect::<Vec<_>>(),
        vec!["postgres"]
    );
    assert_eq!(base.agents.len(), 2, "los agentes del rol se suman");
    assert!(base.agents.iter().any(|agent| agent.id == "backend"));
    assert!(base.agent_filters.contains_key("backend"));
    assert_eq!(base.agents_md.as_deref(), Some("base del worktree"));
}

/// Emite un ticket igual que lo haría el diálogo nativo, pero sin abrirlo.
fn issue(state: &AppState, mode: SessionFileMode, raw: &str) -> (String, String) {
    let canonical = resolve_session_file(raw, mode).unwrap();
    let token = state.issue_session_ticket(mode, canonical.clone()).unwrap();
    (canonical.to_string_lossy().into_owned(), token)
}

#[test]
fn escribe_y_lee_un_json_con_ticket() {
    let dir = temp_dir("escribe");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.json");
    let raw = path.to_string_lossy().into_owned();
    let contents = "{\"hola\":\"mundo\"}\n".to_string();
    let state = session_state("escribe");

    let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &write_path, &contents, false, &write_token),
        Ok(true)
    );

    let (read_path, read_token) = issue(&state, SessionFileMode::Read, &raw);
    assert_eq!(
        read_session_file(&state, &read_path, &read_token),
        Ok(contents)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_sobrescribe_sin_permiso_y_el_token_es_de_un_solo_uso() {
    let dir = temp_dir("sobrescribe");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.json");
    fs::write(&path, "previo").unwrap();
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("sobrescribe");

    let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &write_path, "nuevo", false, &write_token),
        Ok(false)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "previo");
    // El token ya se consumió, incluso sin haber escrito.
    assert!(write_session_file(&state, &write_path, "nuevo", true, &write_token).is_err());

    let (retry_path, retry_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &retry_path, "nuevo", true, &retry_token),
        Ok(true)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "nuevo");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn escribe_markdown_con_ticket_pero_no_lo_acepta_como_import() {
    let dir = temp_dir("markdown");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.md");
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("markdown");

    let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &write_path, "# Sesión\n", false, &write_token),
        Ok(true)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "# Sesión\n");
    assert!(resolve_session_file(&raw, SessionFileMode::Read).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn acepta_los_formatos_de_export_conocidos() {
    assert_eq!(SessionFileFormat::parse(None), Ok(SessionFileFormat::Json));
    assert_eq!(
        SessionFileFormat::parse(Some("json")),
        Ok(SessionFileFormat::Json)
    );
    assert_eq!(
        SessionFileFormat::parse(Some("markdown")),
        Ok(SessionFileFormat::Markdown)
    );
    assert!(SessionFileFormat::parse(Some("pdf")).is_err());
}

#[test]
fn rechaza_extensiones_que_no_son_json() {
    let dir = temp_dir("extension");
    fs::create_dir_all(&dir).unwrap();
    let state = session_state("extension");
    let raw = dir.join("sesion.txt").to_string_lossy().into_owned();

    assert!(resolve_session_file(&raw, SessionFileMode::Write).is_err());
    assert!(resolve_session_file(&raw, SessionFileMode::Read).is_err());
    let markdown = dir.join("sesion.md").to_string_lossy().into_owned();
    assert!(resolve_session_file(&markdown, SessionFileMode::Write).is_ok());
    assert!(resolve_session_file(&markdown, SessionFileMode::Read).is_err());
    assert!(write_session_file(&state, &raw, "{}", false, "token").is_err());
    assert!(read_session_file(&state, &raw, "token").is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rechaza_token_ausente_invalido_o_de_otra_operacion() {
    let dir = temp_dir("token");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.json");
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("token");

    // Sin token o con uno inventado no se escribe nada.
    assert!(write_session_file(&state, &raw, "{}", false, "").is_err());
    assert!(write_session_file(&state, &raw, "{}", false, "inventado").is_err());
    assert!(!path.exists());

    // Un token de lectura no sirve para escribir.
    fs::write(&path, "{}").unwrap();
    let (_, read_token) = issue(&state, SessionFileMode::Read, &raw);
    assert!(write_session_file(&state, &raw, "{}", true, &read_token).is_err());

    // Escritura correcta y lectura posterior con el token de escritura.
    let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &write_path, "{}", true, &write_token),
        Ok(true)
    );
    assert!(read_session_file(&state, &write_path, &write_token).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rechaza_rutas_fuera_de_la_raiz_autorizada() {
    let dir = temp_dir("fuera");
    let root = dir.join("root");
    fs::create_dir_all(&root).unwrap();
    let state = session_state("fuera");
    let allowed = root.join("permitido.json");
    let (_, token) = issue(&state, SessionFileMode::Write, &allowed.to_string_lossy());

    // Otra ruta con el mismo token.
    let other = root.join("otro.json").to_string_lossy().into_owned();
    assert!(write_session_file(&state, &other, "{}", false, &token).is_err());
    assert!(!root.join("otro.json").exists());

    // Intento de salir con `..`, aunque el fichero quede junto a la raíz.
    let escape = root.join("../fuera.json").to_string_lossy().into_owned();
    assert!(write_session_file(&state, &escape, "{}", false, "token").is_err());
    assert!(resolve_session_file(&escape, SessionFileMode::Write).is_err());
    assert!(!dir.join("fuera.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rechaza_ficheros_que_superan_el_tope() {
    let dir = temp_dir("tamano");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("grande.json");
    fs::File::create(&path)
        .unwrap()
        .set_len(SESSION_FILE_MAX_BYTES + 1)
        .unwrap();
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("tamano");

    let (read_path, token) = issue(&state, SessionFileMode::Read, &raw);
    let err = read_session_file(&state, &read_path, &token).unwrap_err();
    assert!(err.contains("máximo"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lee_extension_en_mayusculas() {
    let dir = temp_dir("mayusculas");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.JSON");
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("mayusculas");

    let (write_path, write_token) = issue(&state, SessionFileMode::Write, &raw);
    assert_eq!(
        write_session_file(&state, &write_path, "{}", false, &write_token),
        Ok(true)
    );
    let (read_path, read_token) = issue(&state, SessionFileMode::Read, &raw);
    assert_eq!(
        read_session_file(&state, &read_path, &read_token),
        Ok("{}".to_string())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn rechaza_enlaces_simbolicos() {
    use std::os::unix::fs::symlink;

    let dir = temp_dir("symlink");
    let real = dir.join("real");
    fs::create_dir_all(&real).unwrap();
    let outside = dir.join("fuera.json");
    fs::write(&outside, "{}").unwrap();
    let link = real.join("enlace.json");
    symlink(&outside, &link).unwrap();

    assert!(resolve_session_file(&link.to_string_lossy(), SessionFileMode::Read).is_err());
    assert!(resolve_session_file(&link.to_string_lossy(), SessionFileMode::Write).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

fn feature_record(data_dir: &Path) -> Feature {
    use crate::core::model::FeatureRoot;

    Feature {
        id: "feat-borrar".into(),
        name: "Borrar".into(),
        kind: "feature".into(),
        flow: "standard".into(),
        status: "confirmed".into(),
        brief: "demo".into(),
        instructions: String::new(),
        global_instructions: String::new(),
        issue: None,
        directory: data_dir
            .join("features/feat-borrar")
            .to_string_lossy()
            .to_string(),
        root: Some(FeatureRoot {
            repo_id: None,
            name: "Repo".into(),
            repo_path: data_dir.join("repo").to_string_lossy().to_string(),
            base_branch: "main".into(),
            branch: "feature/demo".into(),
            relative_path: "meta".into(),
            bootstrap: Vec::new(),
            instructions: String::new(),
        }),
        targets: Vec::new(),
        steps: Vec::new(),
        created_at: 1,
        updated_at: 1,
    }
}

#[test]
fn save_feature_y_artefactos_rechazan_carpeta_externa() {
    let data_dir = temp_dir("feature-directory");
    fs::create_dir_all(&data_dir).unwrap();
    let state = AppState::load(data_dir.clone());
    let feature = feature_record(&data_dir);

    let saved = save_feature_inner(&state, feature.clone()).unwrap();
    assert_eq!(saved.id, "feat-borrar");

    let mut external = feature.clone();
    external.id = "feat-externa".into();
    external.directory = temp_dir("feature-fuera").to_string_lossy().to_string();
    let err = save_feature_inner(&state, external.clone()).unwrap_err();
    assert!(err.contains("carpeta de la feature"), "{err}");
    assert!(!Path::new(&external.directory).exists());

    // Aunque un registro legado apunte fuera, escribir el artefacto falla.
    state.features.lock().unwrap().push(external.clone());
    let err = write_feature_artifact_inner(&state, &external.id, "BRIEF.md", "x").unwrap_err();
    assert!(err.contains("carpeta de la feature"), "{err}");
    assert!(!Path::new(&external.directory).exists());

    write_feature_artifact_inner(&state, "feat-borrar", "BRIEF.md", "hola").unwrap();
    assert_eq!(
        fs::read_to_string(data_dir.join("features/feat-borrar/BRIEF.md")).unwrap(),
        "hola"
    );

    fs::remove_dir_all(&data_dir).ok();
}

#[test]
fn el_registro_se_queda_si_falla_la_limpieza_y_se_va_al_reintentar() {
    let data_dir = temp_dir("borrar-feature");
    fs::create_dir_all(&data_dir).unwrap();
    let state = AppState::load(data_dir.clone());
    let feature = feature_record(&data_dir);
    // Carpeta existente pero no registrada como worktree: limpieza fallida.
    fs::create_dir_all(Path::new(&feature.directory).join("meta")).unwrap();
    state.features.lock().unwrap().push(feature.clone());

    let failed = delete_feature_inner(&state, feature.clone(), false).unwrap();
    assert!(!failed.feature_deleted);
    assert_eq!(state.features.lock().unwrap().len(), 1);

    fs::remove_dir_all(Path::new(&feature.directory).join("meta")).unwrap();
    let retried = delete_feature_inner(&state, feature, false).unwrap();
    assert!(retried.feature_deleted, "{:?}", retried.errors);
    assert!(state.features.lock().unwrap().is_empty());
    assert!(!Path::new(&data_dir.join("features/feat-borrar")).exists());

    fs::remove_dir_all(&data_dir).ok();
}

// --- Reparación de workspaces `worktree` en estado `missing` ---

fn run_git(dir: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// Repo git temporal + workspace `worktree` cuyo `worktreePath` (`target`)
/// aún no existe. Devuelve `(state, repo, target, root)`.
fn worktree_repair_state(label: &str, branch: &str) -> (AppState, PathBuf, PathBuf, PathBuf) {
    let root = temp_dir(label);
    let repo = root.join("repo");
    fs::create_dir_all(&repo).unwrap();
    run_git(&repo, &["init", "-q"]);
    run_git(&repo, &["config", "user.name", "test"]);
    run_git(&repo, &["config", "user.email", "test@example.com"]);
    fs::write(repo.join("readme.md"), "hola\n").unwrap();
    run_git(&repo, &["add", "."]);
    run_git(&repo, &["commit", "-q", "-m", "init"]);
    let canonical_repo = repo.canonicalize().unwrap();

    let data_dir = root.join("data");
    let state = AppState::load(data_dir);
    let repo_id = "repo-1".to_string();
    state.repos.lock().unwrap().push(Repo {
        id: repo_id.clone(),
        name: "Repo".into(),
        path: canonical_repo.to_string_lossy().to_string(),
        remote: None,
        provider: "none".into(),
        main_branch: git::main_branch(&canonical_repo),
        profile_id: None,
        bootstrap: Vec::new(),
        created_at: 0,
        updated_at: 0,
    });

    let target = root.join("worktrees").join("feature");
    let target_str = target.to_string_lossy().to_string();
    state.workspaces.lock().unwrap().push(Workspace {
        id: "wt1".into(),
        name: "Feature".into(),
        repo_id: Some(repo_id),
        project_path: target_str.clone(),
        mode: WorkspaceMode::Worktree,
        branch: Some(branch.to_string()),
        worktree_path: Some(target_str),
        base_branch: None,
        ..Workspace::default()
    });

    (state, canonical_repo, target, root)
}

#[test]
fn repair_worktree_monta_sobre_rama_existente() {
    let (state, repo, target, root) = worktree_repair_state("repair-existente", "feature");
    run_git(&repo, &["branch", "feature"]);
    // Commit adicional en la rama principal: la rama `feature` no debe moverse.
    fs::write(repo.join("otro.txt"), "x\n").unwrap();
    run_git(&repo, &["add", "."]);
    run_git(&repo, &["commit", "-q", "-m", "más"]);
    let feature_before = git_out(&repo, &["rev-parse", "feature"]);
    let main_before = git_out(&repo, &["rev-parse", "HEAD"]);

    let outcome = repair_workspace_inner(&state, "wt1").unwrap();

    assert!(target.is_dir(), "el worktree debe recrearse");
    assert!(target.join("readme.md").is_file());
    assert!(
        !target.join("otro.txt").exists(),
        "montar sobre la rama no la actualiza ni la resetea"
    );
    assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
    assert_eq!(git_out(&repo, &["rev-parse", "feature"]), feature_before);
    assert_eq!(
        git_out(&repo, &["rev-parse", "HEAD"]),
        main_before,
        "la rama principal no se toca"
    );
    assert_eq!(outcome.workspace.branch.as_deref(), Some("feature"));
    assert_eq!(
        outcome.workspace.worktree_path.as_deref(),
        Some(target.to_string_lossy().as_ref())
    );
    assert!(
        outcome.workspace.context_hash.is_some(),
        "contextHash actualizado"
    );
    assert!(!outcome.workspace.missing);
    // Persistido en disco.
    let stored = state.workspaces.lock().unwrap()[0].clone();
    assert!(stored.context_hash.is_some());
    assert_eq!(stored.project_path, target.to_string_lossy());
    fs::remove_dir_all(&root).ok();
}

#[test]
fn repair_worktree_recrea_rama_ausente_desde_la_rama_principal() {
    let (state, repo, target, root) = worktree_repair_state("repair-ausente", "feature");
    // No existe la rama `feature`.
    assert!(!git::local_branch_exists(&repo, "feature"));
    let main_tip = git_out(&repo, &["rev-parse", "HEAD"]);

    let outcome = repair_workspace_inner(&state, "wt1").unwrap();

    assert!(target.is_dir(), "el worktree debe recrearse");
    assert!(
        git::local_branch_exists(&repo, "feature"),
        "la rama se recrea"
    );
    assert_eq!(
        git_out(&repo, &["rev-parse", "feature"]),
        main_tip,
        "la rama se recrea desde la rama principal"
    );
    assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
    assert!(outcome.workspace.context_hash.is_some());
    fs::remove_dir_all(&root).ok();
}

#[test]
fn repair_worktree_recrea_rama_ausente_desde_base_guardada() {
    let (state, repo, target, root) = worktree_repair_state("repair-base", "feature");
    // Rama base guardada `release`, distinta de la principal.
    run_git(&repo, &["branch", "release"]);
    let release_tip = git_out(&repo, &["rev-parse", "release"]);
    fs::write(repo.join("otro.txt"), "x\n").unwrap();
    run_git(&repo, &["add", "."]);
    run_git(&repo, &["commit", "-q", "-m", "más"]);
    // La rama `feature` no existe; la base guardada sí.
    state.workspaces.lock().unwrap()[0].base_branch = Some("release".into());

    repair_workspace_inner(&state, "wt1").unwrap();

    assert_eq!(
        git_out(&repo, &["rev-parse", "feature"]),
        release_tip,
        "la rama se recrea desde la base guardada"
    );
    assert!(target.is_dir());
    fs::remove_dir_all(&root).ok();
}

#[test]
fn repair_worktree_falla_si_la_ruta_esta_ocupada_y_no_toca_nada() {
    let (state, repo, target, root) = worktree_repair_state("repair-ocupada", "feature");
    // Carpeta existente con contenido en la ruta destino.
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("importante.txt"), "no borrar\n").unwrap();

    let err = repair_workspace_inner(&state, "wt1").unwrap_err();

    assert!(err.contains("ocupada") || err.contains("existe"), "{err}");
    assert_eq!(
        fs::read_to_string(target.join("importante.txt")).unwrap(),
        "no borrar\n",
        "no se toca una carpeta existente con contenido"
    );
    assert!(!target.join("readme.md").exists());
    assert!(
        !git::local_branch_exists(&repo, "feature"),
        "no se crea rama si la ruta está ocupada"
    );
    fs::remove_dir_all(&root).ok();
}

#[test]
fn repair_worktree_recrea_con_entrada_git_obsoleta_sin_borrar_rama() {
    let (state, repo, target, root) = worktree_repair_state("repair-stale", "feature");
    // Worktree creado por git y luego borrado a mano: entrada obsoleta.
    run_git(
        &repo,
        &[
            "worktree",
            "add",
            "-b",
            "feature",
            target.to_string_lossy().as_ref(),
            "HEAD",
        ],
    );
    fs::remove_dir_all(&target).unwrap();
    assert!(!target.exists());
    assert!(git::local_branch_exists(&repo, "feature"));

    let outcome = repair_workspace_inner(&state, "wt1").unwrap();

    assert!(
        target.is_dir(),
        "el worktree se recrea sobre la entrada obsoleta"
    );
    assert_eq!(git::current_branch(&target).as_deref(), Some("feature"));
    assert!(
        git::local_branch_exists(&repo, "feature"),
        "no se borra la rama"
    );
    assert!(outcome.workspace.context_hash.is_some());
    fs::remove_dir_all(&root).ok();
}

#[test]
fn repair_worktree_rechaza_adhoc_y_principal() {
    for mode in [WorkspaceMode::Adhoc, WorkspaceMode::Principal] {
        let (state, _repo, _target, root) = worktree_repair_state("repair-modo", "feature");
        state.workspaces.lock().unwrap()[0].mode = mode;
        let err = repair_workspace_inner(&state, "wt1").unwrap_err();
        assert!(err.contains("worktree"), "{err}");
        fs::remove_dir_all(&root).ok();
    }
}

#[test]
fn repair_worktree_error_si_el_repo_no_existe() {
    let (state, _repo, _target, root) = worktree_repair_state("repair-repo", "feature");
    state.workspaces.lock().unwrap()[0].repo_id = Some("no-existe".into());
    let err = repair_workspace_inner(&state, "wt1").unwrap_err();
    assert!(err.contains("no existe"), "{err}");

    // Carpeta del repo borrada del disco.
    let (state2, repo, _target, root2) = worktree_repair_state("repair-repo-disco", "feature");
    fs::remove_dir_all(&repo).unwrap();
    let err2 = repair_workspace_inner(&state2, "wt1").unwrap_err();
    assert!(err2.contains("no existe"), "{err2}");

    fs::remove_dir_all(&root).ok();
    fs::remove_dir_all(&root2).ok();
}

#[test]
fn repair_worktree_error_si_falta_la_rama() {
    let (state, _repo, _target, root) = worktree_repair_state("repair-sin-rama", "feature");
    state.workspaces.lock().unwrap()[0].branch = None;
    let err = repair_workspace_inner(&state, "wt1").unwrap_err();
    assert!(err.to_lowercase().contains("rama"), "{err}");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn begin_session_file_valida_formato_y_emite_ticket_usable() {
    let dir = temp_dir("begin");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sesion.json");
    let raw = path.to_string_lossy().into_owned();
    let state = session_state("begin");

    assert!(begin_session_file(&state, &raw, "otro", None).is_err());
    assert!(begin_session_file(&state, &raw, "write", Some("pdf")).is_err());
    assert!(begin_session_file(&state, "relativa.json", "write", None).is_err());

    let ticket = begin_session_file(&state, &raw, "write", Some("json")).unwrap();
    assert_eq!(
        write_session_file(&state, &ticket.path, "{}", false, &ticket.token),
        Ok(true)
    );
    assert!(read_session_file(&state, &ticket.path, &ticket.token).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_settings_valida_y_persiste() {
    use super::settings::{get_settings, save_settings};

    let dir = temp_dir("settings");
    let state = AppState::load(dir.clone());
    let mut settings = get_settings(&state);
    assert_eq!(
        settings.worktrees_root.as_deref(),
        Some(state.worktrees_root().to_string_lossy().as_ref())
    );

    settings.context_idle_minutes = 0;
    assert!(save_settings(&state, settings.clone()).is_err());
    settings.context_idle_minutes = 15;
    settings.worktrees_root = Some("relativa".into());
    assert!(save_settings(&state, settings.clone()).is_err());

    let root = dir.join("worktrees-extra");
    settings.worktrees_root = Some(root.to_string_lossy().into_owned());
    let saved = save_settings(&state, settings).unwrap();
    assert_eq!(saved.context_idle_minutes, 15);
    assert!(root.is_dir());
    let reloaded = AppState::load(dir.clone());
    assert_eq!(get_settings(&reloaded).context_idle_minutes, 15);
    let _ = fs::remove_dir_all(&dir);
}
