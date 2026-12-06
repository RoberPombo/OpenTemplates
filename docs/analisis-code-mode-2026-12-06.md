# Análisis: Code Mode de Claude Code y su equivalente en opencode (2026-12-06)

Fecha: 2026-12-06 · OpenTemplates 0.2.2 · opencode 2.4.5 local · Claude Code 2.1.323+

Consulta: cómo funciona el Code Mode experimental de Claude Code y si OpenTemplates
puede ofrecer algo parecido.

## Resumen

No hay que implementar un runtime de Code Mode. **opencode v2 ya lo trae**: la
herramienta `execute` escribe JavaScript en un runtime con el catálogo de tools,
`search`, namespaces y aislamiento de contexto. OpenTemplates lo hereda en cada
sesión porque no toca `tools` ni deniega `execute` en la config que genera.

Lo que falta es **superficie**: el chat pinta `execute` como una tool más, sin el
código, sin las llamadas anidadas y sin el resultado, justo lo que hace útil a
Code Mode. El trabajo razonable es de UI y de configuración, no de motor.

## 1. Qué es el Code Mode de Claude Code

Fuente primaria: <https://code.claude.com/docs/en/code-mode>. Introducido en
v2.1.323 como experimental y apagado por defecto
(`CLAUDE_CODE_EXPERIMENTAL_CODE_MODE=1`). Solo funciona en sesión interactiva de
terminal con build nativo, modelos Opus/Sonnet/Haiku 5.5 o Fable 5.2 y cuentas
directas o cloud soportadas; no en `-p`, SDK, VS Code, Desktop ni gateways.

Mecánica:

- El modelo no pide `Bash`, `Read` o `Edit` de uno en uno: escribe **un bloque de
  JavaScript** para la tool `REPL`.
- Dentro del script tiene los tools de la sesión como funciones (`$`, `edit`,
  `read`…), puede encadenar resultados dependientes, lanzar llamadas
  independientes en paralelo y **filtrar dentro del script**.
- Al modelo solo le vuelve el **valor de retorno**; los resultados intermedios no
  entran en el contexto. El ejemplo de la doc: buscar con `rg`, editar el
  límite, correr los tests y devolver solo `{ edited, tests }`.
- La conversación sigue mostrando las tool calls (incluido el diff del edit) y no
  el código; `Ctrl+O` abre el transcript viewer con una fila **Code** plegable.
- Límites: la espera del código es de **10 minutos**; en `auto` o
  `bypassPermissions` puede pasar a segundo plano hasta **2 horas**.
- Permisos: en `auto` y `bypassPermissions` el script corre entero sin prompts; en
  el resto de modos se pregunta por cada llamada interna que lo requiera, y una
  regla `ask` sobre `REPL` permite revisar el script antes de empezar. Las reglas
  `deny`/`ask` y los hooks `PreToolUse` se aplican igualmente a cada llamada de
  dentro. En `auto` el clasificador revisa el script, no cada llamada, y no ve
  valores calculados en ejecución. El runtime y las llamadas de fichero, web y
  MCP corren fuera del sandbox de shell de Claude Code; para aislarlos hay que
  usar contenedor o VM.
- Hooks pueden inspeccionar `tool_input.code` y sustituir el resultado
  (`PostToolUse` sobre `REPL`), incluido `toolsUsed` y la redacción de secretos.
- Limitaciones de producto: reanudar exige seguir con Code Mode activo, no hay
  Remote Control, Chrome ni computer use, y no se pueden enviar ficheros a
  conectores. Es una feature que puede desaparecer en cualquier release.

Cifras públicas: Anthropic no publicó números oficiales. InfoQ recoge de una
prueba interna un contexto 20–25 % menor y, en la tarea grande, 37 % menos tokens
y 19 % menos coste; son datos de terceros, no un benchmark reproducible.

La idea no es nueva: Cloudflare la describió antes como “dos tools, `search` y
`execute`” para APIs enormes. Claude Code la aplica a sus tools locales, no a una
API remota.

## 2. opencode v2 ya lo implementa

Evidencia en esta máquina:

- Binario `~/.opencode/bin/opencode` v2.4.5: contiene el runtime de Code Mode, el
  error `Code Mode is disabled for this agent`, los flags
  `experimental.codemode_vm`, `experimental.full_codemode` y
  `experimental.codemode_agents`, y la skill interna `core/codemode-agents`.
- `https://opencode.ai/config.json` declara esos tres flags, y `codemode` como
  booleano por servidor MCP.
- Docs: <https://opencode.ai/docs/tools/#execute>. `execute` corre JavaScript con
  el catálogo de tools; denegarlo con `{"action":"execute","resource":"*"}`
  elimina Code Mode y expone las tools MCP como directas. Las tools anidadas
  conservan sus permisos.
- Changelog:
  - 2.4.0: existe `execute`; Desktop pinta una fila **Execute** con las 10
    últimas llamadas y `+N` para las anteriores; llegan las automatizaciones que
    pueden ejecutar scripts de Code Mode.
  - 2.4.2: `generate_image` y `generate_video` pasan a correr dentro de Code
    Mode (ahorra ~700 tokens fijos por request).
  - 2.4.3: `agent()` y `llm()` con salida validada por JSON Schema, detrás de
    `codemode_agents`; los plugins pueden llamar tools registradas con
    `context.tool.call(name, input)` conservando validación, hooks y permisos.
  - 2.4.4: durabilidad de Code Mode y workers multi-turno detrás de flags.
  - 2.4.5: el catálogo lista namespaces y tools fijadas; el resto se descubre con
    `search`.

El equivalente de `REPL` es `execute`, con más alcance que en Claude:

| Pieza | Claude Code | opencode v2.4.5 |
|---|---|---|
| Tool que ejecuta el código | `REPL` | `execute` |
| Descubrimiento del catálogo | tools del sistema | catálogo + `search` (2.4.5) |
| Namespaces | no | `opencode.session`, worktrees, `browser` |
| Subagentes desde el script | no | `agent()` / `agent.start()` tras `codemode_agents` |
| Llamada a modelo desde el script | no | `llm()` tras `codemode_agents` |
| Imagen y vídeo | tools directas | dentro de Code Mode desde 2.4.2 |
| Automatizaciones | no | scripts de Code Mode por cron, intervalo o evento MCP |
| Superficie en el cliente | fila Code en `Ctrl+O` | fila Execute en Desktop |
| Permisos de llamadas anidadas | reglas y hooks por tool | reglas por tool; plugins con `permission.assert` |
| Sandbox del JS | fuera del sandbox de Bash | runtime del servidor (variante VM con `codemode_vm`) |

## 3. Cómo viaja una ejecución al cliente

Una part real de una sesión v2.4.5 (`session_part`, tabla del `opencode.db`)
guarda todo lo necesario para pintar la fila:

```json
{
  "type": "tool",
  "name": "execute",
  "state": {
    "status": "completed",
    "input": { "code": "const [a, b] = await Promise.all([...]); return { a, b }" },
    "content": [{ "type": "text", "text": "{\"a\":...}" }],
    "metadata": {
      "toolCalls": [
        { "tool": "read", "status": "completed", "input": { "path": "..." } },
        { "tool": "grep", "status": "completed", "input": { "pattern": "..." } }
      ],
      "truncated": false
    }
  }
}
```

`metadata.toolCalls` es la lista de llamadas anidadas; `input.code` es el
JavaScript y `content` el retorno. Con eso se puede reconstruir la fila Execute
sin pedir nada nuevo al servidor.

## 4. Estado en OpenTemplates

- La config generada (`src-tauri/src/config.rs`) no escribe `tools` ni deniega
  `execute`; solo toca `permissions` para las skills y los filtros por agente.
  Por defecto, un modelo con tools recibe Code Mode.
- `src/domain/chat/messages.ts` solo modela `state.status` e `state.input`. El
  `toolDetail` busca `command`, `description`, `filePath`, `path`, `pattern`,
  `query` o `url`, no `code`, así que un `execute` sale con el nombre y sin
  detalle.
- El chat (`Activity` en `Chat.tsx`) pinta nombre y detalle; no hay despliegue de
  código ni de llamadas anidadas, y el tipo no lleva `content`.
- No hay interruptor por perfil ni por agente para Code Mode, ni opción
  `codemode` por MCP en la UI de MCPs.

Conclusión: la app no rompe Code Mode, pero tampoco lo aprovecha. Es el mismo
patrón que el pill de `todowrite`: el motor ya emite la información y la UI
decide si la muestra.

## 5. Opciones

### A. Superficie de solo lectura (recomendada)

- Extender `RawToolState` con `content` y `metadata.toolCalls`, y `ToolActivity`
  con `code`, `result` y `children`.
- Para `name === "execute"`: detalle con el número de llamadas, lista plegable de
  las 10 últimas (`+N` como Desktop) y bloque de código plegable con el JS.
- Tests de `toToolActivity` con una part real de `execute` y con una truncada.
- Coste: ~0,5–1 día. No toca permisos ni config.

### B. A + control por perfil y por MCP

- Toggle “Code Mode” en el perfil que escribe la regla
  `{"action":"execute","resource":"*","effect":"deny"}` para apagarlo. Al
  apagarlo, las tools MCP pasan a listarse directamente y sube el coste fijo en
  tokens: avisar en la UI.
- Toggle `codemode` por servidor MCP (la config ya se genera desde Rust; hoy no
  se expone).
- Exponer, si se quiere, `experimental.codemode_agents` como flag de workspace
  junto a `experimental.todo`.
- Coste: ~1–2 días con tests y textos.

### C. Implementar un Code Mode propio (no recomendado)

Sería posible como plugin de opencode: desde 2.4.3 un plugin puede llamar tools
registradas con `context.tool.call`, y el runtime JS podría vivir en el plugin.
Pero duplica lo que el motor ya hace, pierde `search`, namespaces, hooks y la
durabilidad, y obliga a reimplementar permisos y sandbox en cada versión. Solo
tendría sentido si opencode retirara `execute` o si se cambiara de motor; hoy es
coste sin producto.

## 6. Riesgos y verificación

- **Confianza**: opencode no tiene sandbox de shell por defecto: el JS y las
  tools corren con el usuario del servidor, igual que las tools directas.
  Denegar `execute` no endurece el modelo: lo cambia por tools directas. La
  decisión de seguridad sigue estando en las reglas por tool, no en Code Mode.
- **Aprobaciones**: aprobar `execute` una vez cubre todo el script; las llamadas
  internas siguen pasando por reglas, pero el usuario no ve cada una antes de
  ejecutarse. No conviene poner `execute` en `allow` global por defecto en
  perfiles compartidos.
- **Secretos**: un script puede leer un token y pasarlo a otra llamada; el
  resultado sí entra al contexto. Redactar en hooks del motor, no en la app.
- **Tokens**: con Code Mode el contexto baja porque los intermedios no entran;
  sin él, las tools MCP directas añaden definiciones en cada request. Es una
  razón más para no apagarlo por defecto.

Verificación manual propuesta:

1. Sesión con un modelo con tools: pedir “lee package.json y README en paralelo
   y dime solo los scripts”. Debe aparecer una fila Execute con dos llamadas
   anidadas y devolver un objeto corto.
2. Añadir `{"action":"execute","resource":"*","effect":"deny"}` al perfil:
   `execute` desaparece y las tools MCP se listan directamente.
3. Servidor MCP con `codemode: false`: sus tools se listan directamente aunque
   Code Mode siga activo.
4. Comprobar que el historial persistido y el stream en vivo pintan la misma
   fila, incluida la truncada.

## 7. Recomendación

Hacer **A ahora** y decidir **B** con uso real. No hay que escribir un motor ni
un sandbox: el valor está en que el chat enseñe el código y las llamadas
anidadas, y en que el perfil pueda apagarlo con una regla que el motor ya
entiende. Antes de tocar nada, confirmar en una sesión real de la app que
`execute` aparece con la config actual; la evidencia estática dice que sí, pero
no hay ninguna part `execute` en los `opencode.db` de OpenTemplates todavía.

## 8. Implementado (2026-12-06)

Se implementó la opción **B** en el árbol de trabajo:

- **Chat**: `execute` se mapea a una fila con código plegable, llamadas anidadas
  (`metadata.toolCalls`) y resultado. El texto visible se recorta a 12 000
  caracteres para no inflar el DOM. Tests en `chatMessages.test.ts` y
  `Chat.test.tsx`.
- **Perfil / Code Mode**: interruptor que añade o quita la regla
  `{"action":"execute","resource":"*","effect":"deny"}` en `permissions`. No
  necesita campo nuevo: el render de la config ya copia las reglas del lock.
- **Perfil / MCP**: `directMcps` (Rust `direct_mcps`) escribe `codemode: false`
  al congelar el lock; la UI lo togglea por cada MCP seleccionado. Tests en
  `profiles.rs` y `config.rs`.

Queda pendiente la verificación manual de §6 en una sesión real: no hay ninguna
part `execute` en los `opencode.db` de la app, así que el camino completo
(servidor → stream → historial → chat) no se ha visto todavía con datos reales.

## 9. Qué tools entran de verdad en `execute` (2026-12-06)

Comprobado en una sesión v2.4.5 y en el binario: Code Mode no sustituye a todas
las tools. Cada definición decide con `options.codemode`:

- **En `execute` por defecto**: namespaces (sesión, worktrees, browser),
  automatizaciones, `generate_image`/`generate_video` y las tools MCP o de plugin
  que no pongan `codemode: false`.
- **Directas por defecto; en `execute` solo con `experimental.full_codemode`**:
  `read`, `edit`, `write`, `patch`, `shell`, `webfetch` y `websearch`. Con el flag
  apagado el script no puede llamarlas (`tools.read` responde «Unknown tool») y el
  modelo las sigue llamando fuera del script.
- **Siempre directas**: `glob`, `grep`, `question`, `skill`, `subagent`,
  `todowrite` y la búsqueda de sesiones; no entran en el catálogo ni con
  `full_codemode`.

Consecuencia: hoy Code Mode sirve sobre todo para orquestar MCPs, plugins y
namespaces. Investigar y editar sigue siendo trabajo de tools directas. Para que
un script encadene `read` + `grep` + `edit` hace falta `full_codemode`, que
opencode marca como work in progress. La app ya lo expone por workspace en
Ajustes → Experimental → «Code Mode completo»; al cambiar el flag se estrena
contexto, igual que con `experimental.todo`.
