# Pruebas manuales de UI

## App Tauri real (recomendado)

En Linux, Tauri usa `tauri-driver` + `WebKitWebDriver`. En Ubuntu 26.04 el paquete
se llama `webkitgtk-webdriver`. Esta configuración descarga y extrae el driver sin
`sudo`; `tauri-driver` se instala en el `~/.cargo/bin` del usuario:

```bash
mkdir -p /tmp/opencode/webkit-driver
cd /tmp/opencode
apt-get download webkitgtk-webdriver
dpkg-deb -x webkitgtk-webdriver_*.deb /tmp/opencode/webkit-driver
cargo install tauri-driver --locked
```

Inicia la sesión desde la raíz del proyecto:

```bash
pnpm ui:native
```

El comando compila el binario de desarrollo, arranca Vite y crea una sesión Tauri
WebDriver. Mantén ese terminal abierto y usa el prompt `ui>`:

| Comando | Acción |
|---|---|
| `snapshot` | Texto visible y controles con refs (`e1`, `e2`…) |
| `click e3` / `click Ajustes` | Clic real WebDriver por ref o etiqueta |
| `type e7 texto` | Vacía y escribe en el control |
| `press Enter` / `press Escape e7` | Tecla sobre foco actual o ref |
| `wait Notificaciones` / `wait 500ms` | Espera texto o duración |
| `logs` | Avisos, errores de consola y errores JS desde la carga de página |
| `screenshot` | Guarda PNG en `captures/` del directorio temporal `openconf-ui-native-*` que se imprime al iniciar |
| `quit` o `Ctrl+C` | Cierra la ventana, WebDriver y Vite |

Las refs se renuevan con cada `snapshot`. También se pueden pasar rutas de captura:
`screenshot /tmp/opencode/prueba.png`.

Interacción comprobada con el backend real:

```text
snapshot
click Ajustes
type "Buscar configuración" Rutas y worktrees
click Rutas y worktrees
type "Raíz de worktrees" /tmp/opencode/openconf-ui-native/worktrees-prueba
click "Guardar ajustes"
wait Ajustes guardados.
logs
screenshot /tmp/opencode/prueba.png
quit
```

### Aislamiento y límites

- Tauri, Rust, IPC y WebKitGTK son reales; Vite sirve el frontend actual en modo
  desarrollo, por lo que también aparece «Medir rendimiento».
- `HOME`, XDG (configuración, datos, caché y estado), configuración de Git y `gh`
  se aíslan en un directorio temporal `openconf-ui-native-*` creado con `mkdtemp`. `OPENCODE_BIN` apunta a un
  ejecutable inocuo que falla: no usa la instalación ni los datos reales de
  opencode. Los ajustes escritos desde la app quedan en ese perfil temporal.
- Los comandos Git y las operaciones de archivos que el usuario inicie pueden
  afectar las rutas que elija en la UI. Limita la prueba a repositorios/datos
  desechables. No pruebes borrar, instalar ni publicar sobre datos reales.
- WebDriver opera el DOM del WebView. Diálogos nativos GTK quedan fuera de ese DOM;
  las capturas son de la ventana WebView. El display actual basta; Xvfb solo hace
  falta en entornos sin display.
- Los drivers no forman parte del repo. Si `/tmp` se limpia, repite el bloque de
  instalación. Se puede cambiar sus rutas con `TAURI_DRIVER` y
  `WEBKIT_WEBDRIVER`.

Documentación oficial: [Tauri WebDriver](https://tauri.app/develop/tests/webdriver/)
y [configuración manual](https://tauri.app/develop/tests/webdriver/manual-setup/).

## Fallback frontend

`pnpm ui:sandbox` abre la UI en `http://localhost:1420` para usar el panel de
navegador sin drivers. Usa un puente Tauri mínimo en memoria y **no** ejecuta Rust,
IPC, Git ni archivos. Sirve para layout y navegación visual, no para validar el
backend. Su inyección solo se activa en ese modo y no cambia la CSP ni la build de
producción.
