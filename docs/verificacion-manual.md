# Verificación manual de la UI Slint

Checklist de prueba end-to-end con GUI real, `opencode`, `git`/`gh` y el
paquete `.deb` instalado, pensado para ejecutar antes de retirar Tauri
(`../OpenConfApp`).

> **Estado:** documento creado en P5. **La pasada manual completa sigue
> pendiente**; marcar cada casilla solo tras comprobarla en una sesión gráfica
> real (Wayland/X11) y anotar fecha, commit y entorno en el registro final.

## Preparación

- Binario: `export PATH="$HOME/.cargo/bin:$PATH"` y
  `cargo build --release --offline` (o instalar el `.deb`, bloque 12).
- Dependencias: `opencode` en `PATH`, `~/.opencode/bin` o `OPENCODE_BIN`,
  `git` y, para PR, `gh` autenticado (`gh auth status`). Para el diálogo
  nativo, sesión D-Bus/portal de escritorio (o `zenity`/fallback manual).
- Usar un perfil/directorio de datos temporal o una copia para no tocar datos
  reales. Copia de seguridad del directorio de datos antes de empezar.
- Los bloques están ordenados para reutilizar un workspace y un repositorio de
  prueba desechable; crear repos con commits locales y un remoto de prueba si
  se quiere validar push/PR.

Formato: en cada bloque, **Pasos** indica qué hacer, **Resultado esperado** lo
que debe observarse y **Hecho** es la casilla a marcar.

## 1. Arranque, data dir y migración sobre copia

Data dir actual: `$XDG_DATA_HOME/com.alukard.opentemplates` o, por defecto,
`~/.local/share/com.alukard.opentemplates`. El legado es
`com.alukard.openconf` en la misma base.

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 1.1 | Arrancar con `XDG_DATA_HOME` apuntando a un directorio temporal vacío (`tmp=$(mktemp -d); XDG_DATA_HOME="$tmp/data" cargo run --offline`). | La ventana abre sin pánico; se crea `$tmp/data/com.alukard.opentemplates/` con `settings.json`. | [ ] |
| 1.2 | Con datos de un perfil real de `com.alukard.opentemplates` copiados a `$tmp/data/com.alukard.openconf` (y sin el directorio nuevo), arrancar con ese `XDG_DATA_HOME`. | El legado se renombra a `com.alukard.opentemplates`; los workspaces, repos, perfiles, subperfiles, ajustes y locks aparecen cargados correctamente (con rutas internas migradas si apuntaban al data dir anterior); el directorio legado ya no existe. | [ ] |
| 1.3 | Repetir con ambos directorios presentes (copia en `com.alukard.openconf` y otro perfil en `com.alukard.opentemplates`). | El directorio actual no se modifica ni se pisa; el legado se conserva sin tocar. | [ ] |
| 1.4 | Arrancar sin `opencode` disponible (vaciar `PATH` de `~/.opencode/bin` y desactivar `OPENCODE_BIN`) y con `opencode` real después. | Sin opencode se muestra un aviso/error claro y la UI sigue usable; con opencode el bootstrap carga workspaces y el arranque de workspace funciona. | [ ] |
| 1.5 | Redimensionar/cerrar la ventana y relanzar la app. | No hay estados colgados ni procesos huérfanos; los datos escritos en la sesión anterior persisten. | [ ] |

## 2. Workspaces, repositorios, perfiles y subperfiles

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 2.1 | Crear workspace **Ad-hoc** con nombre y carpeta existente; repetir con nombre vacío y con carpeta inexistente. | El válido aparece en la lista y queda seleccionado; los inválidos muestran error y no crean nada. | [ ] |
| 2.2 | Añadir un repositorio git de prueba (ruta con `~`), listar, asignar perfil y quitarlo con confirmación. | Alta normaliza la ruta; asignar/quitar perfil persiste; quitar abre el modal común y solo elimina tras confirmar. | [ ] |
| 2.3 | Crear workspace **Principal** y **Worktree** desde el repo; comprobar rama, modo y selección. | Se crean con su modo/rama correctos; Worktree usa la raíz de worktrees configurada y aparece en la lista. | [ ] |
| 2.4 | Pulsar **Iniciar**, ver estado/log, **Actualizar log** y **Parar**. | Estados arrancando/activo/parado/suspendido coherentes; el log se refresca; parar no deja servidor vivo. | [ ] |
| 2.5 | En Ajustes → **Perfiles**: crear, duplicar, guardar cambios y borrar un perfil con confirmación. | CRUD persiste y se refleja al reiniciar; borrar pide confirmación y conserva la selección congelada de workspaces. | [ ] |
| 2.6 | En **Subperfiles**: crear, editar instrucciones, guardar y borrar; asignar el perfil del repo desde el formulario. | CRUD y instrucciones persisten; el borrado confirmado no afecta a otros subperfiles. | [ ] |
| 2.7 | En Ajustes → **AGENTS.md**: cargar y guardar en ámbito Máquina, Repo y Perfil. | Cada ámbito carga su contenido y guarda sin pisar los otros; los errores de ruta se muestran en banner. | [ ] |

## 3. Ajustes globales, apariencia y tipografía

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 3.1 | Cambiar **Raíz de worktrees** y **Minutos de inactividad**; probar valores fuera de 1–1440 y guardar. | Los válidos persisten en `settings.json`; los inválidos se rechazan con mensaje visible. | [ ] |
| 3.2 | Cambiar tema entre **Oscuro**, **Claro** y **Pitch Black**, y acento entre **Verde**, **Azul** y **Violeta**. | La previsualización se aplica al instante en toda la ventana y persiste tras **Guardar cambios** y reiniciar. | [ ] |
| 3.3 | Ajustar fuente UI, fuente de código, escalas UI/chat, peso y tamaños de terminal/código. | Los textos y bloques de código cambian de forma coherente, sin cortes graves, y persisten al reiniciar. | [ ] |
| 3.4 | Alternar **Notificaciones nativas** y guardar. | El valor persiste; desactivado no lanza notificación de escritorio y los toasts in-app siguen funcionando. | [ ] |
| 3.5 | Pulsar **Acerca de** en Ajustes y abrir la paleta (`Ctrl+K`) → «Acerca de OpenTemplates». | Se muestra versión `0.2.4`, licencia MIT y atribución `AboutSlint` (Slint 1.19.1 Royalty-free 2.0/GPL-3.0); Escape cierra. | [ ] |

## 4. Contextos y limpieza

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 4.1 | Con un workspace arrancado, abrir Ajustes → **Contextos** y pulsar **Actualizar**. | Aparece el contexto abierto con dueños, estado y detalle; el lease se refleja sin errores. | [ ] |
| 4.2 | Parar el workspace y volver a actualizar; revisar **Contextos candidatos** y pulsar **Recargar**. | El contexto puede quedar suspendido o como candidato solo cuando no tiene dueños ni servidor vivo; no se borra solo. | [ ] |
| 4.3 | Seleccionar un candidato y pulsar **Borrar candidatos**; cancelar una vez y confirmar otra. | Cancelar no borra nada; confirmar muestra el modal común y elimina solo lo seleccionado; un contexto en uso queda bloqueado con motivo. | [ ] |
| 4.4 | Reabrir el workspace y comprobar que el contexto se recrea/reutiliza correctamente. | El workspace arranca de nuevo y no quedan referencias a contextos borrados. | [ ] |

## 5. Archivos de sesión con diálogo nativo

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 5.1 | Abrir un workspace y pestaña **Archivos**; pulsar **Importar (.json)…**. | Se abre el diálogo nativo filtrado a `.json`; cancelar no cambia el estado ni muestra error. | [ ] |
| 5.2 | Elegir un `.json` válido y, después, una ruta con extensión inválida o contenido corrupto. | El válido carga el contenido en «Contenido» con ticket de un solo uso; el inválido muestra error en banner sin escribir nada. | [ ] |
| 5.3 | Escribir contenido, elegir **JSON** y pulsar **Exportar archivo…**, guardando en una ruta nueva. | El diálogo nativo propone `sesion.json`; se escribe el fichero y se confirma en la UI. | [ ] |
| 5.4 | Repetir con **Markdown** (`sesion.md`) y, tras elegir un fichero existente, cancelar y luego confirmar la sobrescritura. | La extensión sugerida es `.md`; cancelar conserva el fichero; confirmar abre «Sobrescribir archivo» y reintenta con ticket nuevo. | [ ] |
| 5.5 | Si no hay portal/D-Bus disponible, desactivar temporalmente el diálogo o lanzar en entorno sin portal y usar el campo de ruta absoluta como fallback. | Importar/exportar siguen funcionando con ruta absoluta, con las mismas validaciones, tickets y confirmación de sobrescritura. | [ ] |
| 5.6 | Hacer doble clic rápido en un botón de importar/exportar y comprobar que no se reutiliza un ticket ni se abre un estado raro. | Solo se completa una operación válida; el segundo intento se rechaza o se ignora con aviso, sin escribir dos veces. | [ ] |

## 6. Git, cambios y pull request

Usar un repositorio de prueba con al menos un commit y cambios locales.

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 6.1 | Pestaña **Cambios** → **Actualizar** con un fichero modificado. | Lista el fichero; **Preparar** lo mueve a preparados y **Quitar** lo devuelve a pendientes; los diffs pendiente/preparado corresponden. | [ ] |
| 6.2 | Escribir mensaje y **Crear commit** con cambios preparados y, aparte, con cambios sin preparar. | Con todo preparado crea el commit y refresca; con cambios pendientes abre «Commit incompleto» (cancelar no commitea, confirmar commitea solo lo preparado). | [ ] |
| 6.3 | Revisar **Commits de la rama** y **Publicar rama** contra un remoto de prueba. | La lista refleja los commits; push publica la rama o muestra el error remoto real sin perder datos. | [ ] |
| 6.4 | En Worktree, fusionar en el workspace usando ruta de worktree origen y rama base opcional. | El merge correcto se aplica; conflictos/errores dejan el destino intacto y avisan. | [ ] |
| 6.5 | En **Pull request y GitHub**: **Comprobar gh**, **Ver PR**, **Ver checks**, **Borrador de PR** y **Crear PR** con `gh` autenticado. | Sin `gh`/sin auth muestra error claro; con auth las consultas y la creación de PR funcionan con los campos base/rama/título/cuerpo. | [ ] |

## 7. Sesiones, chat, streaming y markdown

Requiere workspace arrancado y `opencode` configurado con un proveedor/modelo
operativo.

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 7.1 | Pestaña **Chat** → **Actualizar** y **Nueva sesión**; abrir **Sesiones**. | Lista las sesiones reales, crea una nueva, la selecciona y el botón **Sesiones** muestra/oculta el historial. | [ ] |
| 7.2 | Enviar un mensaje y observar el turno completo. | El mensaje aparece, llega streaming incremental sin congelar la UI y al terminar se guarda en el historial. | [ ] |
| 7.3 | Pedir una respuesta con encabezados, listas, tabla, código con lenguaje y reglas. | El render markdown muestra bloques de código con lenguaje, tablas, listas, reglas y texto con estilos; el scroll es usable. | [ ] |
| 7.4 | Provocar una petición de permiso y un formulario de preguntas. | Permiso permite **Siempre**, **Una vez** o **Rechazar**; el formulario se responde y el turno continúa o se rechaza correctamente. | [ ] |
| 7.5 | Durante un turno, parar con `Ctrl+.` o paleta → **Parar el turno**. | El turno se interrumpe, el stream local se limpia y el estado deja de estar ocupado. | [ ] |
| 7.6 | Abrir **Objetivo…**, guardar un criterio con turnos/coste máximos, reiniciar y luego quitarlo. | El objetivo persiste por sesión en `goals.json`, se reabre con sus valores y **Quitar** lo elimina. | [ ] |
| 7.7 | Cortar el servidor/opencode a mitad de turno y volver a intentar enviar. | El error se muestra en banner/toast y la UI permite recuperar/refrescar sin pánico ni bloqueo. | [ ] |

## 8. Features, pasos, coordinador, delegaciones y race

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 8.1 | Pestaña **Features** → **Nueva feature**; probar los cuatro tipos (**Feature**, **Fix**, **Hotfix**, **Chore**) y validar nombre vacío. | El formulario valida y guarda; la feature aparece en la lista con su tipo; nombre vacío se rechaza. | [ ] |
| 8.2 | Rellenar brief, root/metarepo y targets (uno por línea) y guardar; editar y guardar instrucciones. | Targets se parsean y persisten; las instrucciones del runner se guardan y recargan. | [ ] |
| 8.3 | **Preparar pasos** y **Provisionar**; revisar worktrees/AGENTS creados y la lista de **Pasos**. | Se expanden los pasos y se provisionan solo los worktrees que falten; errores de git/ruta se muestran sin corromper la feature. | [ ] |
| 8.4 | En los pasos, usar **Aprobar**/**Finalizar** cuando aplique; cancelar con Escape cuando haya diálogo. | El estado del paso avanza solo tras la acción correcta y se conserva al refrescar. | [ ] |
| 8.5 | En **Coordinador y descomposición**: **Lanzar coordinador**, editar `DECOMPOSITION.md` y **Aprobar descomposición**. | El encargo se genera desde la feature; la descomposición inválida se rechaza con motivo y la válida actualiza la feature. | [ ] |
| 8.6 | En **Artefactos**, crear/editar y **Guardar artefacto** (incluidos `BRIEF.md`, `NOTES.md`, `DECOMPOSITION.md`, `RECON-/PLAN-/VERIFY-<scope>.md`). | Los artefactos válidos se guardan y recargan; nombre inválido se rechaza. | [ ] |
| 8.7 | **Previsualizar borrado** de la feature y confirmar con el modal. | El preview enumera worktrees/ramas que se quitarán/conservarán; confirmar elimina solo lo indicado y conserva ramas base/publicadas/en uso. | [ ] |
| 8.8 | Pestaña **Delegaciones** → **Actualizar** y **Crear delegación** con sesión padre, tarea, criterio y agente/modelo opcionales. | Lista/crea la delegación en el workspace; campos obligatorios vacíos se rechazan; el estado se refresca. | [ ] |
| 8.9 | Pestaña **Race** → **Actualizar**, **Nueva carrera** con dos modelos, **Estimar coste** y **Crear carrera**. | Valida modelos/campos, muestra estimación y crea la carrera; errores de proveedor se reflejan sin perder la carrera. | [ ] |
| 8.10 | En las corridas de la carrera, usar **Elegir** y **Descartar**, confirmando y cancelando en el modal. | La acción elegida solo se aplica tras confirmar; cancelar no cambia la carrera; **Reiniciar**/**Cerrar** funcionan. | [ ] |

## 9. Terminal

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 9.1 | Seleccionar un workspace y abrir pestaña **Terminal** (o `Ctrl+\``). | Se inicia una PTY en el workspace, se pinta el prompt y el estado de conexión es estable. | [ ] |
| 9.2 | Ejecutar comandos con salida normal, colores/escape y una orden larga; usar **Enviar** o Enter en el campo. | La salida se renderiza con colores y secuencias de control, el scroll/estado es usable y el foco de teclado responde. | [ ] |
| 9.3 | Cambiar Filas/Columnas y pulsar **Redimensionar**; probar valores 0, 501 o texto. | Los valores válidos redimensionan la PTY/screen; los inválidos muestran error sin romper la terminal. | [ ] |
| 9.4 | Abrir terminal en dos workspaces distintos y luego **Reiniciar** y **Cerrar**. | Las sesiones están aisladas por workspace; reiniciar sustituye la sesión; cerrar termina el proceso y no deja huérfanos. | [ ] |
| 9.5 | Salir del shell con `exit` e intentar escribir después. | Se muestra el código de salida/estado finalizado y se rechaza escribir hasta reiniciar. | [ ] |

## 10. Preview y media

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 10.1 | Pestaña **Preview**, introducir una URL/puerto local (`http://localhost:5173`), **Aplicar y sondear**. | Valida y normaliza la URL, muestra estado del sondeo y errores legibles si no responde. | [ ] |
| 10.2 | Pulsar **Abrir**. | Se abre la URL en el navegador externo del sistema. | [ ] |
| 10.3 | Con una app web local, rellenar **Origen app** y pulsar **Iniciar proxy**; luego **Abrir proxy** y **Detener proxy**. | Aparecen URL base, token y nonce del selector; la página pasa por el proxy loopback con selector inyectado; detener invalida el acceso y un segundo proxy sustituye al anterior. | [ ] |
| 10.4 | En **Media e imágenes**, cargar una imagen local PNG/JPEG (ruta o `file://`) y una remota `http(s)`; después **Limpiar**. | La imagen se decodifica y pinta en Slint con sus dimensiones; **Limpiar** la quita; formato inválido o URL rota muestra error. | [ ] |
| 10.5 | Confirmar que el preview usa navegador externo y no hay webview HTML incrustada. | El comportamiento coincide con la diferencia documentada en `docs/paridad-slint.md`. | [ ] |

## 11. Atajos, paleta de comandos y handlers

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 11.1 | Pulsar `Ctrl+K` (y el botón **Paleta (Ctrl+K)**); escribir para filtrar, moverse con flechas, Enter y Escape. | La paleta abre/cierra, filtra por etiqueta/palabras clave, selecciona con flechas/Enter y Escape no deja estado colgado; los atajos efectivos coinciden con Ajustes. | [ ] |
| 11.2 | Probar atajos por defecto según contexto: `Ctrl+N`, `Ctrl+.`, `Ctrl+Shift+D`, `Ctrl+Shift+V`, `Ctrl+\``, `Ctrl+Alt+←/→`. | Cada uno ejecuta la acción solo cuando el contexto lo permite (servidor/sesión/turno/workspace); con campos editables Escape se comporta correctamente. | [ ] |
| 11.3 | Paleta → **Nuevo workspace** (`workspace.create`). | Abre el alta de workspace y tras crear selecciona el nuevo. | [ ] |
| 11.4 | Paleta → **Eliminar el workspace** (`workspace.delete`) en adhoc y en worktree con cambios sin commitear. | Adhoc pide confirmación común; worktree sucio pide segunda confirmación; cancelar en cualquier paso no borra; confirmar elimina y conserva la rama. | [ ] |
| 11.5 | Con sesión activa, paleta → **Exportar la sesión activa** (`session.export`) y **Exportar… Markdown** (`session.export-markdown`); sin sesión activa, comprobar que aparecen deshabilitadas con motivo. | Con sesión abre el diálogo `rfd`/fallback, exporta JSON versionado o Markdown saneado y respeta sobrescritura/tickets; sin sesión el motivo es «Abre una sesión para poder exportarla.». | [ ] |
| 11.6 | Durante un turno, paleta → **Parar el turno** (`session.stop`); en reposo, comprobar que está deshabilitado con motivo. | En turno interrumpe, pausa el objetivo activo y limpia el stream; en reposo muestra el motivo de deshabilitado. | [ ] |
| 11.7 | Con sesión activa, paleta → **Definir el objetivo** (`session.goal`); sin sesión, comprobar deshabilitado. | Abre el editor del objetivo y guarda en `goals.json`; sin sesión indica que hace falta abrir una. | [ ] |
| 11.8 | Paleta → **Mostrar sesiones en la barra lateral** (`panel.sessions`) y comandos de paneles (`panel.workspace/files/chat/diff/features/delegations/race/terminal/preview/close`). | `panel.sessions` muestra/oculta el historial; los demás cambian de pestaña o cierran el panel/overlay según corresponda. | [ ] |
| 11.9 | Paleta → **Panel del workspace** (`panel.toggle`). | Aparece deshabilitado con el motivo explícito de que la UI Slint no tiene inspector lateral plegable. | [ ] |
| 11.10 | Paleta → **Parar el workspace** (`workspace.stop`), **Ajustes del workspace** (`workspace.settings`) y **Acerca de OpenTemplates** (`app.about`). | `workspace.stop` solo activo con servidor; `workspace.settings` abre Ajustes; `app.about` abre el diálogo Acerca de. | [ ] |

## 12. Overlays, confirmaciones y notificaciones nativas

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 12.1 | Abrir cada confirmación destructiva (quitar repo, borrar perfil/subperfil, workspace, contextos, feature, sobrescribir fichero, commit incompleto, acciones de race). | Todas usan el mismo modal con backdrop, título/mensaje, **Confirmar/Cancelar**, estilo de peligro cuando toca y cierre con Escape. | [ ] |
| 12.2 | Cancelar y confirmar en una acción destructiva real de prueba. | Cancelar/Escape no modifica datos; confirmar ejecuta la acción y refresca la UI. | [ ] |
| 12.3 | Provocar errores y fines de tarea con **Notificaciones nativas** desactivadas. | Se muestran toasts in-app persistentes con **Descartar** y el banner de error correspondiente; no se pierde ninguno al llegar varios. | [ ] |
| 12.4 | Activar **Notificaciones nativas** con un daemon de notificaciones de escritorio disponible y repetir un fin de tarea/error. | Llega la notificación del escritorio además del toast; si el daemon falla o no existe, la app no cae y quedan toast/banner como fallback. | [ ] |

## 13. Empaquetado `.deb` instalado

| # | Pasos | Resultado esperado | Hecho |
| --- | --- | --- | --- |
| 13.1 | `packaging/build-deb.sh` y revisar `dpkg-deb --info` / `--contents target/dist/*.deb` y `dpkg -c`. | Genera `opentemplates_0.2.4_<arch>.deb` con binario en `/usr/bin/opentemplates-ui`, `.desktop`, iconos hicolor 32/128/256/512, copyright MIT y `Depends` calculado; sin scripts de maintainer ni datos de usuario. | [ ] |
| 13.2 | En una máquina/VM/entorno limpio de Linux, instalar con `sudo apt install ./target/dist/opentemplates_0.2.4_<arch>.deb` (o `dpkg -i` resolviendo dependencias). | Instala sin errores de dependencias; `opentemplates-ui --help`/arranque funciona y el menú de aplicaciones muestra OpenTemplates con su icono. | [ ] |
| 13.3 | Validar el `.desktop` instalado con `desktop-file-validate /usr/share/applications/opentemplates.desktop`. | Validación limpia; `Exec=opentemplates-ui %U`, `Icon=opentemplates` y `StartupWMClass=OpenTemplates` coinciden con el binario/icono. | [ ] |
| 13.4 | Lanzar la app instalada en Wayland y en X11, abrir el diálogo nativo de importar/exportar y repetir el arranque/migración de datos del bloque 1 sobre una copia. | La app arranca, detecta `opencode`/`git`, el diálogo nativo funciona con portal (y con fallback si no hay portal) y los datos del usuario se conservan. | [ ] |
| 13.5 | Desinstalar con `sudo apt remove opentemplates`. | Quita binario, `.desktop` e iconos sin borrar `~/.local/share/com.alukard.opentemplates` ni datos de usuario. | [ ] |

## Registro de la pasada manual

Rellenar al completar la checklist:

- Fecha:
- Commit/versión: `0.2.4` (`git rev-parse HEAD`: )
- Entorno: distro / kernel / Wayland o X11 / versión de `opencode` / `gh` / `git`
- Resultado: bloques 1–13 en verde / incidencias encontradas:
- Incidencias o diferencias observadas respecto a `docs/paridad-slint.md`:
- Decisión sobre retirada de Tauri/`../OpenConfApp`: pendiente / apta / bloqueada por

## Pasada automatizada de humo (2026-12-31)

Prueba real con GUI (app `opentemplates-ui` en un servidor X anidado,
`XDG_DATA_HOME` aislado con copia de los datos de usuario, `opencode` real y
repo git temporal):

- Arranque, carga de repos existentes y lista de workspaces: OK.
- Crear perfil/plantilla (`prueba-ui`) y asignarlo a un repo temporal: OK.
- Crear workspace `principal` desde ese repo y arrancarlo (`opencode serve`
  real): OK, estado activo y log visible.
- Crear sesión de chat, enviar «Crea un archivo hola.txt con un saludo»:
  streaming/respuesta visible y archivo `hola.txt` creado en el repo: OK.
- Cambios/git: listar `hola.txt`, preparar, ver diff preparado y crear commit:
  OK.
- Terminal: abrir PTY, ejecutar `echo hola-desde-terminal` y ver salida: OK.
- Preview: sondear URL local (HTTP 200 y aviso X-Frame-Options): OK.
- Paleta (`Ctrl+K`) y diálogo «Acerca de» con `AboutSlint`: OK.

Bugs de UI detectados y corregidos en esta pasada:

- `ui/app-window.slint`: los paneles de workspace usaban `visible:` y
  reservaban espacio en el layout aunque no se vieran, empujando el contenido
  de las demás pestañas hacia abajo; cambiados a `if`.
- Panel de chat: el área de conversación/compositor no ocupaba el ancho
  disponible y el `TextArea` quedaba invisible; corregido el layout.
- Terminal: el área de salida colapsaba dentro del `ScrollView` de la página;
  ahora tiene altura fija de 280 px y muestra la salida del PTY.

Observaciones menores no bloqueantes: el markdown inline con backticks se
muestra con los backticks visibles en Slint, y la fuente monoespaciada del
terminal depende de las fuentes instaladas. La prueba se hizo con datos
aislados; los datos reales del usuario no se modificaron.
