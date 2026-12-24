# Auditoría de refactor — seguridad, rendimiento, code smells, Sonar, arquitectura y tests

Fecha: 2026-12-24. Base: `develop` en `3395033`, versión `0.2.4`.
Alcance: frontend `src/` (41.801 líneas TS/TSX de producción, 130 ficheros de test) y backend `src-tauri/src/` (20.805 líneas Rust, 30 ficheros). No se ha modificado código de producción.

## 1. Veredicto y métricas base

**Estado general: sano, sin hallazgo crítico ni alto explotable, pero con dos frentes claros de refactor:** (a) endurecer tres puntos de seguridad defensiva y (b) reducir la concentración de responsabilidades en componentes/hooks/catálogos y en `commands.rs`, que es donde están casi todos los code smells y la deuda de mantenibilidad.

| Comprobación | Resultado |
|---|---|
| `check:layers` | ✅ 214 ficheros (domain 112, presentation 101, App 1), 0 violaciones |
| `typecheck` | ✅ |
| `oxlint` | ✅ 0 errores, 13 warnings (5 `memo-dependencies`, 3 `set-state-in-effect`, 2 `exhaustive-effect-dependencies`, 1 `exhaustive-deps`, 1 `jsx-a11y`, 1 `no-shadow`) |
| `oxfmt --check` | ✅ |
| Vitest | ✅ 130 ficheros, **1175 tests** en 7,0 s |
| Cobertura frontend | statements **79,91 %** (9316/11657), branches **76,16 %**, funciones 75,97 %, líneas 82,04 % |
| Build / bundle | ✅ inicial **435,75 kB / 515 kB** (84,6 % del tope; 127,12 kB gzip) |
| Rust | ✅ **193 tests**, 3 ignorados (`opencode` real y 2 de red/puertos); `clippy --all-targets -D warnings` limpio |
| `cargo audit` | ✅ 0 vulnerabilidades; 3 avisos *unmaintained* sin fix (`zbus_names`, `zvariant`, `zvariant_derive`) |
| `pnpm audit` | ✅ 0 vulnerabilidades |
| Árbol de dependencias | 7 actualizaciones menores disponibles (vite, @base-ui/react, plugin-react, oxfmt, oxlint, pnpm, typescript); todas exact-pinned |
| Grafo de imports | 1 ciclo solo de tipos: `domain/chat/messages.ts` → `todos.ts` → `messages.ts` |
| Comandos Tauri | 100 registrados ↔ 100 invocados desde frontend, sin huérfanos ni nombres rotos |
| `any` / `innerHTML` / `dangerouslySetInnerHTML` / `eval` / `console` / TODO | 0 (el único `any` es el literal HTML `step="any"`) |
| Sonar | ⚠️ **sin proyecto configurado en el repo** (`sonar-project.properties` no existe; no hay token/credenciales; el servidor local responde pero exige auth). No se han podido leer issues ni quality gate; se ha hecho análisis equivalente con oxlint, cobertura, complejidad y duplicación. |

Evolución desde la auditoría del 2026-11-26: 692 → 1175 tests (+483), cobertura 79,1 → 79,9 %, bundle inicial 410 → 435,75 kB (el margen con el tope de 515 baja del 20,5 % al 15,4 %), `useChat`/`Inspector`/`useWizard` ya se partieron, pero siguen quedando piezas grandes y los catálogos nuevos añadieron duplicación.

---

## 2. Seguridad

### 2.1 Fortalezas verificadas (no relajar)

- **CSP y capabilities**: `script-src 'self'`, sin `unsafe-inline`/`unsafe-eval` en scripts; `frame-src` solo loopback (`localhost`/`127.0.0.1`); `connect-src` loopback + IPC + `'self'`; capabilities mínimas (`core:default`, `dialog:default`, `updater:default`, `process:allow-restart`, `notification:default`); sin plugin `fs`/`shell`; iframe de preview con `sandbox` y en otro origen.
- **Proxy de preview** (`preview_proxy.rs`): upstream fijo validado loopback, host-check anti DNS-rebinding, revalidación de IP en cada conexión, no sigue redirecciones fuera de loopback, token de sesión obligatorio con comparación en tiempo constante, `postMessage` validado por origen + `source` + nonce + versión, recursos propios servidos sin `unsafe-inline`. El modelo de confianza está documentado en `docs/seguridad.md`.
- **Ficheros de sesión**: diálogo nativo en Rust (el webview no elige ruta), ticket un-solo-uso de 5 min ligado a modo y ruta canónica, rechazo de symlinks y `..`, extensión `.json`/`.md`, tope 32 MiB, consumido siempre.
- **Artefactos de feature**: allowlist `BRIEF.md`/`DECOMPOSITION.md`/`NOTES.md` y prefijos `RECON-`/`PLAN-`/`VERIFY-`, sin `/`/`\`/`..`, tope 1 MiB. El borrado de la carpeta de feature comprueba que está bajo `<dataDir>/features/<id>` (`managed_feature_directory`), así que un `directory` forjado no puede borrar una carpeta arbitraria.
- **Enlaces**: `safeExternalUrl` bloquea esquemas ejecutables y caracteres de control; se usa en `Markdown` y `RequestDock`. `open_external` valida `http(s)` y lanza el navegador sin shell.
- **Superficie web**: 0 sinks XSS en TS (`innerHTML`, `dangerouslySetInnerHTML`, `eval`, `new Function`), 0 `any` real, 0 `@ts-ignore`, 0 `localStorage` fuera de `data/`, 0 `window.confirm` fuera de adaptadores, regla de capas verde y 100/100 comandos Tauri emparejados.
- **Cadena de suministro**: npm exact-pinned + lockfile, Cargo.lock, CI con `--frozen-lockfile`, `cargo test --locked`, `cargo-deny`, CodeQL, gitleaks pre-commit, updater firmado y secretos fuera del repo; auditorías limpias.

### 2.2 Hallazgos (por prioridad)

| # | Sev. | Hallazgo | Evidencia | Impacto | Arreglo propuesto |
|---|---|---|---|---|---|
| S1 | **Media** | SSRF en descarga de catálogos MCP/plugins | `mcp_catalog.rs:402` y `plugin_catalog.rs:367`: `reqwest::Client::builder().timeout(...)` sin política de redirecciones ni filtro de IP/host; `normalize_url` acepta cualquier `http(s)` (`mcp_catalog.rs:165`, `plugin_catalog.rs:162`); `mcp_catalog_scan`/`plugin_catalog_scan` reciben la fuente desde el webview (`mcp_catalog.rs:679`, `plugin_catalog.rs:604`). | Un webview comprometido (vector ya contemplado en el modelo de amenaza) puede usar estos comandos Rust para alcanzar LAN, loopback o metadatos cloud (`169.254.169.254`) saltándose la política loopback-only de `preview_probe` y la CSP `connect-src`. Con redirecciones, el host validado puede cambiar a uno interno. | Centralizar un cliente HTTP seguro: `redirect(Policy::none())` o validar cada salto; resolver host y rechazar IP privadas/link-local/loopback/multicast/unspecified (o allowlist explícita de hosts públicos); mantener timeout y tope de bytes; tests con loopback y redirección a loopback. Decidir si se permite `http` o solo `https`. |
| S2 | **Media/baja** | `save_feature` confía en `feature.directory` y escribe fuera de `dataDir/features` | `commands.rs:897-918`: solo valida `id`/`name`; llama a `artifacts::ensure_issue(&feature)` (`artifacts.rs:67-77`) que hace `create_dir_all` + `fs::write(ISSUE.md)`. `write_feature_artifact` (`commands.rs:1036`) y `artifacts::write` escriben `BRIEF.md`/`NOTES.md`/prefijos en la ruta forjada. | Escritura de ficheros `.md` con nombres acotados en cualquier ruta del usuario (p. ej. forjando `directory` hacia un repo o config). El borrado ya está protegido, pero la escritura no. | En `save_feature`/`write_feature_artifact` canonicalizar y exigir que `feature.directory` cuelgue de `dataDir/features` (o `worktreesRoot`), rechazar symlinks y `..`; validar también `targets[].relativePath`/`branch`/`repoPath` contra los repos registrados. Añadir test de ruta fuera del árbol. |
| S3 | **Baja** | Cinco componentes pintan `href` sin pasar por `safeExternalUrl` | `PullRequestCard.tsx:199,216,238`, `FeatureIssuePicker.tsx:195,262`, `McpCatalogSection.tsx:380,467,509`, `SkillCatalogSection.tsx:369`, `PluginCatalogSection.tsx:377` usan `href={...}` directo (con `target="_blank" rel="noreferrer"`). | Hoy las URLs vienen de `gh`/catálogos y están validadas por backend (`normalize_url` / GitHub), así que el riesgo residual es bajo; pero se salta el único saneador central y cualquier fuente futura no validada podría colar `javascript:`. | Componente `ExternalLink` o envolver todos los `href` externos con `safeExternalUrl` (devolver `<span>` si es inválido). Test unitario de que un `javascript:` se pinta como texto. |
| S4 | **Baja** | `validate_app_origin` es demasiado permisivo | `preview_proxy.rs:135-146`: solo rechaza vacío, `@`, espacios y controles; acepta cualquier texto como `app_origin` (p. ej. `https://evil.test/path`). Se inyecta en `runtime.js`/`selector.js` como `parentOrigin` y se usa como `targetOrigin` de `postMessage`. | El iniciador sólo puede ser el webview de la app, que ya conoce su origen; impacto real limitado, pero conviene validar con `Url::parse` y aceptar solo orígenes esperados (`tauri://localhost`, `http://tauri.localhost`, `https://tauri.localhost`, `http://localhost:1420` en dev) sin ruta/query/fragmento. | Validar `scheme://host[:port]` exacto y lista blanca; añadir test con origen arbitrario. |
| S5 | **Baja** | Redacción de secretos en logs por palabra clave | `server.rs:160-171`: `write_log` redacta una línea solo si contiene la palabra `password`; el fichero `server.log` se abre sin permisos explícitos. | Si `opencode` llega a imprimir el password (o cualquier otra credencial/URL con auth) en una línea sin la palabra, se persiste en claro en `<appdata>/contexts/<hash>/logs/server.log`. | Redactar también el valor literal del password/flags `--password`/`token=`/`authorization`; crear el log con permisos `0600` en Unix; test con línea que contenga el password sin la palabra. |
| S6 | **Baja** | Argumentos git/gh sin validación de refs (defensa en profundidad) | `git::commits` construye `format!("{}..HEAD", base.trim())` y lo pasa como argumento (`git.rs:652-671`); `push_args` pasa `branch` sin `--` (`git.rs:408-415`); `delete_branch`/`worktree_add` usan `branch`/`base` sin comprobar `-` inicial ni `git check-ref-format --branch`. | Un webview comprometido podría inyectar opciones de git (p. ej. `base = "-n1"`), no RCE directo pero sí comportamiento inesperado o desactivar comprobaciones. Los valores normales vienen slugificados del frontend. | Rechazar refs vacías/que empiecen por `-`, validar con `git check-ref-format --branch` o regex estricta, y usar `--` donde git lo admita. Añadir tests. |
| S7 | **Nota** | `preview_proxy_start` crea y consume un ticket en la misma llamada | `commands.rs:2752-2797`: inserta `PreviewProxyTicket` y lo extrae/consume inmediatamente en dos bloques de lock seguidos. | No es vulnerabilidad; es **teatro de seguridad** que sugiere una garantía que no existe (no hay consumidor externo) y añade complejidad y locks. | Eliminar el ticket interno y dejar sólo la validación de upstream + token de sesión, o convertir el arranque en flujo real emitir/consumir si se quiere mantener el patrón. Documentar por qué. |
| S8 | **Nota** | `img-src https:` y URLs de media | CSP `tauri.conf.json` permite `img-src 'self' data: blob: https:`; `MediaPanel.tsx:150,188` pinta `<img src={thumbnail.url}>` con datos de la sesión; el CSP no tiene `media-src` (cae en `default-src 'self'`). | Imágenes remotas https cargan directo desde el webview (fuga de IP/referrer si el backend devolviera URL externa); está asumido en la CSP actual y no se debe ampliar. | Mantener como riesgo aceptado documentado; si el backend sólo sirve assets locales, restringir `img-src` a `'self' data: blob:` en una revisión conjunta de CSP. |

### 2.3 Sobre Sonar

No hay `sonar-project.properties`, ni workflow de Sonar, ni credenciales en el entorno. El servidor Sonar local responde `200` en `/api/system/status`, pero la API de proyectos sin autenticación devuelve vacío, así que **no se ha podido extraer la lista real de issues ni el quality gate**. Además, extensiones SonarLint están instaladas en VS Code pero sin connected mode en este repo.

Recomendación: si se quiere gate Sonar, añadir `sonar-project.properties` (sources `src`, tests, lcov, exclusiones de `dist`/`src-tauri/target`/tests) y un job/Quality Gate con token en CI. Mientras tanto, `oxlint` + `check:layers` + cobertura + este informe cubren las reglas equivalentes más importantes (complejidad, duplicación, capas, seguridad JS, cobertura).

### 2.4 Dependencias

- `pnpm outdated`: `vite 8.4.4→8.4.5`, `@base-ui/react 1.9.0→1.10.0`, `@vitejs/plugin-react 6.3.1→6.4.0`, `oxfmt 0.83.0→0.84.0`, `oxlint 1.98.0→1.99.0`, `pnpm 12.29.0→12.30.1`, `typescript 7.0.2→7.1.2` (todas exact-pinned). No urgente; el cooldown de Dependabot las irá trayendo.
- `cargo audit`: 0 vulnerabilidades, 3 avisos *unmaintained* sin fix (transitivos de `zbus`/`tauri-plugin-notification` en Linux). `chrono` ya no aparece. Mantener vigilancia.

---

## 3. Rendimiento

| # | Sev. | Punto | Evidencia | Impacto | Propuesta |
|---|---|---|---|---|---|
| P1 | Media | Polling global cada 5 s sin comparar estado | `useWorkspaces.ts:163-189`: `tick` llama a `status()` + `runtime()` cada 5 s y hace `setContexts(items); setRuntime(states)` con objetos nuevos siempre, aunque nada cambie. | Re-render de `App` (y `WorkspaceView` si está montado) cada 5 s aunque esté en reposo; 2 IPC/5 s por ventana abierta. El sondeo de pestaña oculta ya está bien resuelto. | Comparar por igualdad estructural antes de `setState`; subir cadencia cuando no hay servidores/actividad; parar el intervalo si no hay nada corriendo y reactivar con eventos; o mover el estado a un store selectivo. |
| P2 | Media | Inspector: 4–5 peticiones en paralelo cada 5 s (2 min) y luego cada 15 s | `useInspectorData.ts:62-70, 330-405`: `loadSnapshot` (vcs.status, vcs.get, usage.limits, mcp.list, resources.usage), `refreshSession`, `refreshStats` y opcional `refreshContext`. `resources::snapshot` duerme 120 ms (`resources.rs:135`) y lee `/proc` en cada llamada. | Mientras el dock está abierto: ~5–6 llamadas/5 s, y cada `snapshot` mantiene una tarea 120 ms. Sólo corre con foco/visible (bien), pero el coste es alto para un panel de fondo. | Backoff exponencial según inactividad; no pedir `usage.limits`/`resources` si no está la pestaña correspondiente; cachear el snapshot de recursos o separar su cadencia; considerar eventos push del servidor en vez de polling. |
| P3 | Media | `state.save()` serializa y reescribe los 6 stores en cada cambio, sin lock global | `state.rs:183-218`: clona workspaces, repos, features, profiles, subprofiles y settings y llama a seis `save_*` pretty-printed. Hay **24 llamadas** a `state.save()` repartidas por `commands.rs` y `feature_runner.rs`. | Cada cambio pequeño (perfil, workspace, feature, settings) reescribe todo; con muchos datos crece el coste de I/O y el riesgo de carrera: dos saves concurrentes pueden intercalar clones y persistir un snapshot viejo sobre uno nuevo (lost update). | Un lock de guardado (`Mutex<()>`) o guardar solo el store afectado (`save_workspaces`, `save_features`…); valorar JSON compacto; debounce si se esperan ráfagas. Añadir test de dos saves concurrentes. |
| P4 | Media | Bloqueo síncrono dentro de comandos `async` de Tauri | `commands.rs`: `delete_feature` (931), `update_workspace_profile` (1505), `delete_workspace` (1641), `start_profile` (1780), `start_workspace` (1918), `stop_workspace` (1981), `delete_contexts` (2141) y `feature_runner` llaman a `git::*`, `std::fs` y `std::process::Command` síncronos. `process::execute` (`process.rs:14-70`) hace busy-wait de 20 ms con dos hilos por proceso. | Tareas Tokio bloqueadas durante operaciones lentas (fetch git, borrar árboles, `gh`); en el peor caso serializa el runtime de IPC y congela otras operaciones. | Envolver las partes síncronas pesadas en `tokio::task::spawn_blocking` (o migrar `process::execute` a `tokio::process` con timeout); revisar `preview_probe`/catálogos; no bloquear el hilo async con `std::fs::canonicalize` masivo. |
| P5 | Baja | Caché ETag sin tope de bytes | `catalogEtagFetch.ts:23,128,172,190`: 64 entradas máximo, pero cada entrada guarda un `ArrayBuffer` completo del cuerpo (clone + arrayBuffer); sin límite de bytes. | Respuestas grandes de `/api/agent`/`/api/config` retenidas en memoria más el clon transitorio; en sesiones largas puede crecer el RSS del webview. | Añadir tope por entrada y total (p. ej. 1 MiB/entrada, 8 MiB total) y evict LRU; no cachear si `content-length` supera el tope. |
| P6 | Baja | `useRace` duplica la carga y el mapeo del catálogo | `useRace.ts:140-200` repite `model.list`/`agent.list` y el mapeo/filtrado/orden que ya están en `domain/chat/selection` y `useChat.ts:308-362`. | Peticiones duplicadas cuando coinciden chat y carrera; dos fuentes de verdad que pueden divergir; dos efectos que mantener. | Extraer `useChatCatalog` o helpers de dominio reutilizables; compartir caché de catálogo por servidor/workspace. |
| P7 | Baja | Sin virtualización del historial de chat y sólo 1 `memo` en componentes | `Chat.tsx:336` pinta todos los `messages` con `MessageRow` memoizado (`Chat.tsx:635`); no hay virtualización ni paginación visual (se cargan hasta 200 mensajes). `reload` completo al cambiar de sesión y `reloadIncremental` para novedades. | Con historiales largos o streaming rápido, el coste de render/scroll crece; el incremental ya ayuda en novedades. | Medir con `PerformanceCapture`; si hace falta, virtualizar/plegar mensajes antiguos (cargar 50 + “ver más”) antes de meter una librería. |
| P8 | Baja | Bundle al 84,6 % del presupuesto | `check:bundle`: 435,75 kB / 515 (127,12 kB gzip). Diferidos: `TerminalDock` 476,79 kB total, `SettingsDialog` 196,32, `WorkspaceView` 178,53, `Select` 165,61. El inicial subió ~26 kB desde 409,53 (nov-29). | Poco margen (79 kB) antes de tener que trocear; `WorkspaceView` ya es lazy, pero el chunk inicial incluye el shell de la app y el chat. | Antes de subir el tope, mover algo más a lazy (`ChangesPanel`, `Upload?` no; valorar `RaceView`/`WorkspaceSessions`) o dividir por rutas; no tocar el presupuesto sin medir `pnpm analyze`. |

Nota positiva: los docks pesados (xterm, Inspector, Preview, Settings, WorkspaceView) ya están en `lazy()`; los tests corren en 7 s; `MessageRow` memoizado y las cachés ETag están bien encaminados.

---

## 4. Code smells y métricas tipo Sonar

### 4.1 Complejidad y tamaño (lo más importante)

No hay measurement de Sonar, pero con TSC/AST aproximado salen **76 funciones ≥ 80 líneas y 51 ≥ 120 líneas** en producción TS; ramas contadas de forma aproximada (umbral Sonar de complejidad cognitiva suele estar en 15).

| Fichero | Líneas totales | Función principal (líneas aprox.) | Ramas aprox. | Comentario |
|---|---:|---:|---:|---|
| `presentation/components/settings/ProfileEditorDialog.tsx` | 1072 | `ProfileEditorDialog` 897 | 116 | Varias pestañas, I/O de AGENTS.md, catálogo de modelos, proveedores, guardado/borrado: demasiadas responsabilidades en un componente. |
| `App.tsx` | 907 | `App` 819 | 133 | 20+ estados, paleta, atajos, updater, features, menú contextual, **lazy** imports. |
| `presentation/hooks/useChat.ts` | 830 | `useChat` 748 | 138 | Composición de 6 subhooks, pero aún con catálogo con reintentos, reducer, selección, SSE, envío y notificaciones. |
| `presentation/components/Inspector.tsx` | 1078 | `Inspector` 728 | 134 | Render de 5+ pestañas y derivados; la carga ya está en `useInspectorData`, pero la vista sigue enorme. |
| `presentation/hooks/useRace.ts` | 627 | `useRace` 528 | **151** | Orquestación de carrera + catálogo duplicado + reconciliación + merge; el mayor branching del frontend. |
| `presentation/components/settings/McpCatalogSection.tsx` | 588 | `McpCatalogSection` 556 | 66 | Casi idéntico a Skill/Plugin (ver duplicación). |
| `presentation/hooks/useFeatures.ts` | 529 | `useFeatures` 508 | 70 | Carga, provisión, aprobación, coordinador, pasos, borrado y polling. |
| `presentation/components/settings/PluginCatalogSection.tsx` | 532 | `PluginCatalogSection` 502 | 60 | Duplicado del anterior. |
| `presentation/components/WorkspaceView.tsx` | 571 | `WorkspaceView` 480 | 101 | Servidores/contextos, docks, perfil, gates de terminal/preview/chat. |
| `presentation/components/settings/SkillCatalogSection.tsx` | 482 | `SkillCatalogSection` 453 | 53 | Tercer catálogo casi clonado. |
| `presentation/components/PreviewDock.tsx` | 494 | `PreviewDock` 446 | 65 | Preview + selector + postMessage + envío de prompt. |
| `presentation/components/SettingsDialog.tsx` | 511 | `SettingsDialog` 428 | 52 | Navegación + varias secciones; ya hay secciones extraídas, pero sigue acoplando mucho. |
| `presentation/components/ChangesPanel.tsx` | 660 | `ChangesPanel` 422 | 73 | Diff + stage + commit + rama; el resaltado intralínea añadió más lógica. |
| `data/opencodePayloads.ts` | 1194 | `toServerEvent` / `describeSessionLogEvent` | 47 / 70 | Frontera completa del servidor en un solo fichero; debería partirse por área. |
| `src-tauri/src/commands.rs` | **3508** | `create_workspace` 258, `render_config` 199, `delete_workspace` 134 | — | 100 comandos Tauri + lógica de workspaces/perfiles/features/settings en un módulo. |
| `src-tauri/src/preview_proxy.rs` | 1620 | `parse_upstream_response` 123, `handle_request` 93 | — | Proxy completo en un fichero; al menos la seguridad está bien separada en funciones. |
| `src-tauri/src/config.rs` | 1309 | `render_config` 199 | — | Render de config + catálogo MCP + assets; candidato a dividir. |
| `src-tauri/src/git.rs` | 1096 | — | — | Envoltorio git con tests densos; OK como módulo, vigilar fns largas. |
| `src-tauri/src/feature_runner.rs` | 1086 | `start_runner` 116, `update_feature_target_profile` 124 | — | Runner + perfiles + estado. |

Otras funciones TS grandes: `useInspectorData` 355, `WorkspaceSessions` 376, `App` 819, `ReposSection` 335, `PullRequestCard` 332, `useChatSessions` 320, `useChatGoal` 318, `useWorkspaceSettingsForm` 298, `FilesPanel` 284, `FeatureDialog` 280, `useTerminal` 261, `useWizard` 252, `FeatureIssuePicker` 247.

### 4.2 Duplicación

- **Tres secciones de catálogo clonadas** (`McpCatalogSection` 588 + `SkillCatalogSection` 482 + `PluginCatalogSection` 532 ≈ 1600 líneas): mismas tarjetas de fuentes, añadir/borrar/restaurar, escanear, seleccionar, instalar, estados de busy/resultados, secciones de fuentes y pickers. El análisis de ventanas de 8 líneas da ~170 ventanas duplicadas en TS (42 no solapadas), concentradas aquí y en `ProfileCatalogPickers` (490 líneas, cobertura 16 %). → Extraer `useCatalogSources`/`CatalogSourcesPanel` + `CatalogResults` genéricos; cada sección queda en su política/columnas y se elimina ~40-50 % de líneas.
- **Tres módulos de catálogo Rust** (`mcp_catalog.rs` 970 + `skill_catalog.rs` 1013 + `plugin_catalog.rs` 841 ≈ 2824 líneas): repiten `default_sources`, `validate_sources`, `save_sources/load_sources`, `fetch_catalog`, `normalize_url` y helpers de descarga/truncado. → Módulo `catalog_store`/`catalog_http` compartido (validación de fuente, persistencia y fetch seguro), dejando en cada catálogo sólo el parseo de su dominio. Esto además resuelve S1 en un único sitio.
- **Helpers de test `run_git`** repetidos en `features.rs`, `feature_delete.rs`, `bootstrap_candidates.rs`, `git.rs`, `commands.rs` y `skill_catalog.rs` (~4 copias); `temp_dir`/fixtures repetidos en Rust y en tests TS. Consolidar en un módulo `test_support` (Rust) y helpers compartidos (TS).
- **Catálogo de modelos/agentes en `useRace`** vs `useChat`/`domain/chat/selection` (P6).
- **Hrefs externos** duplicados en 5 componentes sin el helper común (S3).
- `data/opencodePayloads.ts` tiene 1195 líneas y 56 funciones; los helpers `record/text/count/list/texts` son utilidades de frontera que podrían vivir en un módulo común si se parte por áreas (models/usage, messages/assets, forms/permissions, events/logs).

### 4.3 Otros smells

- **Ciclo de módulos** `domain/chat/messages.ts` ↔ `domain/chat/todos.ts` (solo import de tipos en `todos.ts:9`, pero el grafo lo marca). Mover `latestTodoList` o el tipo `ChatMessage` a un módulo neutral/`todos` sin depender de `ChatMessage`, o pasar `AgentTodo` a `messages` y eliminar el import inverso. Es un cambio de 10 líneas y elimina el único ciclo.
- **Casos de uso passthrough**: 13 de 27 son envoltorios de una línea sobre el puerto (`Add/Remove/Restore/Scan` × 3 catálogos y `DeleteFeature`). Añaden ceremonia, tests triviales y métodos `provideX` en `CompositionRoot`; la auditoría anterior ya lo señaló. → Mantener los que tienen política real (`DeleteWorkspace`, `ApplyWorkspaceSettings`, `StartFeature`, `LaunchCoordinator`, `LaunchStep`, `AdvanceStep`, `ApproveDecomposition`, `CleanupContexts`, `RepairWorkspace`, `CreateWorkspace` con validación) y que los hooks de catálogo llamen al puerto directamente o a un único `CatalogService`.
- **`types.ts` con fan-in 72**: DTOs del backend compartidos por dominio, data y presentación. Es el contrato y es cómodo, pero mezcla tipos de areas; a medio plazo dividir por dominio (workspace, feature, profile, settings) para no acoplar todo a un fichero.
- **`CompositionRoot` con 59 imports y ~25 métodos `provideX`**: centraliza bien, pero la explosión de passthrough engorda la API. Al reducir usecases passthrough baja sola.
- **80 `oxlint-disable`**: casi todos justificados con comentario (efectos de carga externa, resets intencionales, `role` de combobox/modal, `sandbox` del iframe). No es deuda grave, pero conviene no normalizar que cada efecto nuevo necesite excepción: muchos vienen de `setState` síncrono en efectos de reset; valorar `key` por sesión/workspace o `useSyncExternalStore`/reducers para estados que se resetean.
- **`preview_proxy_start`**: ceremonia de ticket muerta (S7).
- **`oxlint` warnings**: 13 warnings, 10 son de dependencias/memoización en React (`memo-dependencies` / `exhaustive-deps`) en `App`, `WorkspaceView`, `useChat`, `useRace`, `WorkspaceSessions`, `TypographySettings`, `RaceControls`, `WorkspaceContextMenu`. Revisar uno a uno: algunos son falsos positivos documentados, pero un `memo` con dependencias de más puede causar renders extra y un `exhaustive-deps` en `WorkspaceContextMenu` puede ser un bug latente.
- **Unwrap/expect en producción Rust**: solo 10, casi todos invariantes locales (`repo validado`, `objeto recién creado`, `servidor comprobado`) y 1 `unwrap` en `preview_proxy.rs:1066` con `chars().next()` sobre un `rest` no vacío (aunque conviene `let Some(ch) = ... else`). No es un problema sistémico; los 490 `unwrap` restantes están en tests.

---

## 5. Clean Architecture

Lo que está bien y conviene preservar:

- Regla de dependencias verificada por script: `presentation → domain ← data`, 214 ficheros, 0 violaciones; `domain/` no importa React/Tauri/SDK/`localStorage`/data/presentation.
- Puertos explícitos en `domain/repositories` (24 ficheros), adaptadores en `data/` que normalizan errores y payloads (`opencodePayloads`, `TauriGateways`), CompositionRoot inyectable y sobrescribible en tests.
- Dominio rico y bien testeado: `domain` 93,9 % statements / 86,1 % branches; chat, race, features, workspace, shared con buena densidad de tests; la lógica nueva (inbox, revert, find) se añadió con dominio + tests.
- Frontera opencode estrecha: `any` real 0, `ChatServer` estructural, `OpencodeChatGateway` único que conoce el SDK, `opencodePayloads` único que conoce la forma cruda.
- 100 comandos Tauri emparejados 1:1 con el frontend; no hay comandos muertos ni invocaciones a nombres inexistentes.

Deuda arquitectónica:

1. **Presentación todavía concentra demasiada lógica**: los hooks extraídos ayudaron, pero `ProfileEditorDialog`, `App`, `Inspector`, `useChat`, `useRace`, `useFeatures` y las 3 secciones de catálogo siguen siendo "god components/hooks" por tamaño y ramas. La regla práctica de ≤300 líneas por hook/≤400 por componente se está incumpliendo en ~15 ficheros.
2. **Adaptadores poco probados**: `OpencodeChatGateway` 19,5 %, `TauriGateways` 34,9 %, `tauriCommands` 24,8 %, `TerminalGateway` 32,9 %, `TauriSessionFiles` 0 %, `TauriNotificationGateway` 0 %, `TauriFolderPicker` 0 %, `TauriUpdateGateway` 20 %. Justo las fronteras de seguridad (tickets, ficheros, terminal) tienen poca cobertura TS; el contrato se confía al tipado de `invoke` (que no valida el nombre del comando en runtime).
3. **Ciclo de tipos** en `domain/chat` (arriba) y **13 casos de uso passthrough**.
4. **`preview_proxy_start`**: el patrón ticket se replica pero no se usa de verdad; confunde la lectura de seguridad.
5. **Rust**: `commands.rs` mezcla 100 comandos y lógica de negocio; `config.rs` y `feature_runner.rs` también son grandes. La arquitectura interna de Rust no tiene una separación tan clara como el frontend (sí hay módulos por área, pero `commands.rs` actúa de "god module" de orquestación y persistencia). `state.rs::save` centraliza persistencia de forma transversal.

---

## 6. Tests

### 6.1 Cobertura por área

| Área | Statements | Branches | Funciones |
|---|---:|---:|---:|
| `domain` | **93,9 %** (3242/3452) | 86,1 % | 803/812 |
| `presentation` | 77,2 % (5202/6735) | 71,7 % | 1432/1893 |
| `data` | **62,7 %** (675/1076) | 71,9 % | 176/402 |
| Raíz `src` (`App.tsx`, `main.tsx`, `CompositionRoot`…) | 60,1 % (197/328) | 61,1 % | 74/152 |
| `perf` (instrumentación dev) | 0 % | 0 % | 0/12 |

Rust: 193 passed, 3 ignorados. El ignorado de `context_lifecycle` requiere `opencode` real; los otros dos son de red/puertos (`preview`, `server`). No hay medición de cobertura Rust (`cargo-llvm-cov` no está en el gate).

Ficheros con cobertura más baja (statements):

- Adaptadores/frontera: `TauriSessionFiles.ts` 0 %, `TauriNotificationGateway.ts` 0 %, `TauriFolderPicker.ts` 0 %, `TauriUpdateGateway.ts` 20 %, `tauriCommands.ts` 24,8 %, `TerminalGateway.ts` 32,9 %, `TauriGateways.ts` 34,9 %, `OpencodeChatGateway.ts` 19,5 % (aunque se cubre a través de fakes, no del adaptador real).
- UI/hooks: `ProfileCatalogPickers.tsx` 16 %, `SkillsSection.tsx` 0 % (14 stmts, componente pequeño), `useUpdater.ts` 52 %, `App.tsx` 54,9 %, `useWizard.ts` 57,5 %, `ProfileEditorDialog.tsx` 64 %, `Inspector.tsx` 66,5 %, `WorkspaceView.tsx` 67,5 %, `CoordinatorPanel.tsx` 55 %, `useFeatures.ts` 71,7 %, `useChatGoal.ts` 73,8 %, `useWorkspaces.ts` 78,4 %.
- `FeatureSessionChat`/`StepChat`/`CoordinatorChat`: 0 % pero son envoltorios pequeños (3–7 statements).
- Buena cobertura relativa: `useChat` 85,8 %, `useChatInbox` 95,6 %, `useChatRevert` 89,4 %, `useChatRequests` 93,8 %, `useSessionLogs` 94,4 %, `useSessionAssets` 90,9 %, `useChatSessions` 84,9 %, `Markdown`/dominio chat >90 %.

No hay `coverage.thresholds` en `vitest.config.ts` ni subida de cobertura en CI. Un umbral realista (p. ej. 78 % statements / 73 % branches global, y mínimo 70 % en `data/`) evitaría retrocesos sin bloquear el refactor.

### 6.2 Calidad de los tests

- **Pirámide sana en dominio** (~470+ tests node), casos de uso con fakes y tests de componente/integración con CompositionRoot fake; nada de red real.
- **Test smells**:
  - `Chat.test.tsx`: 1089 líneas, 44 tests, **56 `toHaveBeenCalled`** y 65 `waitFor`; `opencodePayloads.test.ts`: 1151 líneas, 49 tests; `fakes.ts`: 1110 líneas. Son suites que mezclan protocolo + UI + integración; al refactorizar se vuelven lentas de navegar y frágiles al cambiar contratos.
  - Varias aserciones son de protocolo/argumentos exactos del gateway (`session.create`, `message.list`); son contrato con opencode y está bien tenerlas, pero convendría separar los tests de contrato del adaptador (`OpencodeChatGateway`) de los tests de comportamiento de `Chat` (usar `getByRole`/texto visible).
  - `Inspector.test.tsx` usa 24 `vi.fn`, 16 `toHaveBeenCalled`, 2 `vi.mock`; `useRace.test.tsx` 26 `toHaveBeenCalled`; acoplan a implementación. Reutilizar `makeFakeClient` y reducir mocks.
  - Falta un test/guardarraíl de contrato entre `tauriCommands.ts` y `lib.rs` (ahora mismo hay paridad 100/100, pero un renombrado en Rust pasaría typecheck). Un test Node que compare las claves de `api` con `generate_handler!` y un smoke de adaptadores (mock de `invoke`) es barato y valioso.
  - Falta test de `catalogEtagFetch` con tope de bytes (cuando se añada) y de los nuevos SSRF/route guards.
  - Tests ignorados/manuales: V-SUSP-01 y verificación GUI/CSP siguen siendo manuales (documentado); no contarlos como cubiertos.

### 6.3 Tests prioritarios a añadir en el refactor

1. Backend Rust: `fetch_catalog` rechaza loopback/privadas/redirect a bloqueada; `save_feature`/`write_feature_artifact` rechazan `directory` fuera del árbol; git refs con `-`; redacción de logs con password literal.
2. Frontend: `ExternalLink`/saneado de href; `useWorkspaces` no re-renderiza si el poll devuelve lo mismo; `TauriSessionFiles`/`TerminalGateway` con `invoke` mockeado; adaptador `OpencodeChatGateway` cubriendo los métodos de mayor riesgo (revert/inbox/log/export sanitize).
3. Tests de dominio ya existentes: mantenerlos como red de seguridad antes de partir `useChat`/`useRace`/catálogos; no tocar comportamiento.

---

## 7. Plan de refactor recomendado (ordenado y verificable)

### P0 — Arreglos pequeños de seguridad y bajo riesgo (1–2 días)

1. **SSRF de catálogos (S1)**: módulo compartido `catalog_http`/`safe_fetch` con `redirect(Policy::none())`, filtro de IP tras resolución (rechazar privadas/loopback/link-local/multicast/unspecified; permitir sólo públicas o allowlist) y tests de loopback/redirección. Aplicar en `mcp_catalog.rs` y `plugin_catalog.rs` (y decidir política para `skill_catalog`).
2. **Validar `feature.directory` (S2)**: en `save_feature`/`write_feature_artifact`, canonicalizar y exigir prefijo `dataDir/features` (o worktrees root), rechazar symlinks y `..`; tests de ruta externa.
3. **`ExternalLink` con `safeExternalUrl` (S3)** en los 5 componentes; test de `javascript:`.
4. **Endurecer `validate_app_origin` (S4)**, redacción de logs (S5), refs git (S6), eliminar teatro del ticket de preview (S7), romper ciclo `messages↔todos`.
5. **CI/Sonar**: decidir si se añade `sonar-project.properties` + job; añadir `coverage.thresholds` y test de paridad de comandos.

Verificación P0: `pnpm check`, `pnpm build && pnpm check:bundle`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo audit`, `pnpm audit`, tests nuevos. Gate verde y sin cambios de comportamiento fuera de los guards.

### P1 — Cohesión donde más duele (refactor principal, 1–2 semanas)

Orden sugerido (de menor a mayor riesgo, con tests antes):

1. **Catálogos TS (mayor retorno/línea)**: extraer `useCatalogSources` + componentes de fuentes/resultados compartidos; quedan `McpCatalogSection`/`SkillCatalogSection`/`PluginCatalogSection` con sólo su modelo y render específico. Verificar con los tests existentes de `SettingsLibrarySections`/`*CatalogSection` + añadir tests de `ProfileCatalogPickers` (16 % cobertura).
2. **Catálogos Rust**: extraer validación/persistencia/fetch común (encaja con S1); los 3 módulos se quedan en parseo y modelo. Tests existentes + nuevos de fetch/validación.
3. **`data/opencodePayloads.ts`**: partir por áreas con reexports (`models`, `usage`, `messages`, `assets`, `permissions/forms`, `events/logs`) sin cambiar firmas; los 49 tests de payloads se pueden dividir igual, mejorando navegación. `OpencodeChatGateway` añade tests de contrato.
4. **`ProfileEditorDialog.tsx` (1072)**: extraer `useProfileDraft` (draft + guardado/borrado), `useProfileAgentsMd` (carga/guardado repo/global/máquina), `ModelsTab`/`ProviderDiscovery`, y dejar el modal como tabs+composición. Objetivo: componente <400 líneas, hooks <300.
5. **`useChat.ts` (830)**: extraer `useChatCatalog` (carga con reintentos + selección de modelos/agentes/comandos/skills, reutilizable por `useRace`) y `useChatStream` (suscripción SSE + dispatch + notificaciones); `useChat` queda como composición ~250 líneas. Tests de `Chat`/`useChat*` existentes como red.
6. **`useRace.ts` (627, 151 ramas)**: extraer el catálogo compartido, separar reconciliación/limpieza de IM (cleanup, merge) de la máquina de estados de presentación, y dividir `launchRun` (hoy >100 líneas) en helpers con tests de dominio existentes.
7. **`App.tsx` (907) y `WorkspaceView.tsx` (571)**: extraer estado/derivados de selección/contexto/races a hooks (`useAppShellState`, `useActiveContext`); dividir `WorkspaceView` por paneles/cliente. `App` objetivo <300 líneas.
8. **Rust `commands.rs` (3508)**: agrupar comandos en módulos por área (`commands/workspaces.rs`, `commands/features.rs`, `commands/settings.rs`, `commands/profiles.rs`, `commands/git.rs`/re-exportar `#[tauri::command]` en `lib.rs`), extrayendo `create_workspace`, `delete_workspace`, `repair_workspace_inner` a servicios con tests. No cambiar nombres de comandos registrados.
9. **`useInspectorData`/`Inspector.tsx`**: `Inspector` sólo render + subcomponentes por pestaña (`SessionTab`, `ContextTab`, `UsageTab`, `McpTab`, `ResourcesTab`); mantener `useInspectorData`.

Verificación P1 por paso: suite completa en verde, `check:layers`, cobertura sin bajar de umbral, build/bundle dentro de 515 kB (o bajar si se puede). Commit por paso, sin mezclar comportamiento y refactor.

### P2 — Rendimiento y robustez (después o en paralelo por equipos)

1. `state.save` con lock global y guardado selectivo por store; test de concurrencia.
2. `spawn_blocking` en comandos async con git/fs/process pesados; revisar `process::execute` (timeout/async).
3. Polling: `useWorkspaces` con comparación estructural/backoff; Inspector con backoff por pestaña; compartir catálogo con `useRace`.
4. Tope de bytes/LRU en `catalogEtagFetch`.
5. `useMemo`/warnings de hooks: revisar los 10 warnings de dependencias/memoización y eliminar renders extra; medir con `PerformanceCapture` antes/después.
6. Bundle: vigilar margen (435,75/515); si una feature lo supera, lazy de `ChangesPanel`/otras vistas antes de tocar presupuesto.

### P3 — Tests y tooling

- Subir cobertura de adaptadores/frontera (objetivo `data/` ≥75 %) y de `ProfileCatalogPickers`/`ProfileEditorDialog`/`WorkspaceView`/`useWorkspaces`.
- Partir `Chat.test.tsx` y `opencodePayloads.test.ts`; separar contrato vs UI; reutilizar `src/tests/fakes.ts` (que también conviene trocear por áreas).
- Tests Rust de seguridad y `cargo llvm-cov` opcional; mantener los 3 ignorados documentados como manuales (V-SUSP-01).
- Configurar Sonar o SonarLint conectado si se quiere quality gate; mientras tanto, mantener `oxlint` sin warnings nuevos y umbrales de cobertura.

---

## 8. Qué NO merece la pena tocar ahora

- CSP, capabilities, `preview_probe`/proxy de preview, tickets de ficheros de sesión y artefactos: están bien resueltos y documentados; sólo añadir los guards de S1–S7, no rehacer.
- `domain/` puro: cobertura 93,9 % y buena separación; no moverlo salvo el ciclo de tipos y los helpers reutilizables.
- `types.ts`: aunque tenga mucho fan-in, cambiarlo ahora sería un refactor transversal grande y arriesgado; posponer hasta que P1 esté estable.
- `CompositionRoot`/puertos: el patrón es correcto; sólo reducir passthrough cuando se toquen los catálogos.
- Actualizaciones mayores de dependencias: no hay majors urgentes; las menores pueden esperar al PR de Dependabot.

---

## 9. Evidencia reproducible y limitaciones

Comandos ejecutados (2026-12-24, Node 26.15.0, pnpm 12.29.0, Rust estable):

```bash
pnpm check:layers
pnpm typecheck
pnpm exec oxlint
pnpm exec oxfmt --check
pnpm test -- --reporter=dot          # 130 ficheros, 1175 tests
pnpm test:coverage                    # 79,91 % stmts / 76,16 % branches
pnpm build && pnpm check:bundle       # 435,75 kB / 515 kB (127,12 kB gzip)
pnpm audit                            # sin vulnerabilidades
pnpm outdated                         # 7 actualizaciones menores
cd src-tauri
cargo test --locked                   # 193 passed, 3 ignored
cargo clippy --all-targets --locked -- -D warnings   # limpio
cargo audit                           # 0 vulns, 3 unmaintained sin fix
```

Análisis programáticos adicionales: grafo de imports (1 ciclo de tipos, 0 violaciones de capas), AST/líneas por función (76 fns ≥80 líneas, 51 ≥120), ventanas duplicadas de 8 líneas (TS ~170 / 42 no solapadas; Rust 179 / 46), tamaño de ficheros y tests, cobertura por área/fichero, cruce de comandos Tauri (`generate_handler!` vs `invoke`: 100/100), búsqueda de sinks/patrones peligrosos (`any`, `innerHTML`, `eval`, `console`, `TODO`, `unwrap` productivo, `Command::new`).

Limitaciones:

- **Sonar real no consultado**: sin proyecto/token/credenciales; el quality gate y los issues de Sonar quedan pendientes de tener acceso. Las métricas de complejidad/duplicación son aproximaciones programáticas, no el motor de Sonar.
- **Rust sin cobertura de líneas**: no se ejecutó `cargo-llvm-cov`; los 3 tests ignorados y las verificaciones GUI/CSP/V-SUSP-01 siguen siendo manuales.
- No se ha abierto la app en GUI ni se ha probado contra `opencode` real; este informe es estático + suite de tests/compilación.
- No se ha modificado ningún fichero de producción; solo este informe.
