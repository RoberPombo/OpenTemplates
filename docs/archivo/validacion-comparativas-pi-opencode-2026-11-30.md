# Validación de comparativas públicas: Pi vs OpenCode

Fecha: 2026-11-30 · OpenTemplates 0.2.2 · Pi 1.7.0 · opencode 2.4.2

Alcance: revisión de comparativas y benchmarks públicos recientes (septiembre–
noviembre de 2026, con algunos de agosto como corroboración), contrastados con las
mediciones locales de `docs/analisis-pi-como-motor-2026-11-30.md`. No he ejecutado
un benchmark propio; este documento valida qué se puede afirmar y qué no.

## Resumen

1. **La reputación de Pi es real, pero sobre todo en eficiencia**: menos tokens
   fijos por turno, menos coste y menos contexto inicial. En corrección es
   competitivo, no dominante.
2. **El estudio independiente más fuerte (HarnessTax) no incluye OpenCode**:
   compara Pi con Claude Code y Codex. Sirve para decir "un harness mínimo es
   competitivo y mucho más barato", no para decir "Pi es mejor que OpenCode".
3. **Las comparaciones directas Pi vs OpenCode son mixtas y dependen del modelo**.
   Hay casos donde gana Pi y casos donde gana OpenCode por 6–9 puntos. Los estudios
   con muestras grandes y controladas no muestran una superioridad universal.
4. **Para OpenTemplates, el argumento serio de Pi es el coste/contexto**, no la
   corrección. Y ese argumento hay que medirlo dentro de la app, porque la app añade
   permisos, agentes, MCPs e instrucciones que cambian el harness.

## Qué dicen los estudios

| Estudio | Fecha | Qué mide | Resultado relevante | Fuerza |
|---|---|---|---|---|
| **HarnessTax** (UC Berkeley Sky Lab + Arena) | 2026-09-16 | 21 pares modelo-harness; SWE-bench Lite y Terminal-Bench 2.0; 30 tareas × 3 intentos | Pi alcanza la frontera coste-éxito con 4 tools. El efecto del harness en acierto queda en ±2% (SWE-bench Lite) y ±5% (Terminal-Bench); Claude Code cuesta ~2× Pi. **No incluye OpenCode** | Alta, académica |
| **Red Hat RH SWE-bench** | 2026-10-21 | Repos enterprise, sobre todo Go; varios modelos y harnesses | Mismo modelo Qwen3.6-27B: Pi 46,8% vs OpenCode 44,0%. Pero GPT-OSS-120B: OpenCode 29,4% vs Pi 23,0%; Nemotron-120B: OpenCode 30,8% vs Pi 21,6% | Alta, empresa |
| **NVIDIA Nemotron** (evaluación oficial) | 2026 (consultado 30-11) | SWE-bench Pro y Terminal-Bench 2.1 con harnesses sin modificar | Pi 46,92 / 48,31; OpenCode 41,04 / 55,06; Claude Code 49,45 / 59,55; Codex 47,26 / 61,80. Pi gana SWE Pro, pierde Terminal | Alta para el modelo, media para harness |
| **Composio** | 2026-08-21 | 30 tareas de tool-use con apps reales (Gmail, Sheets, Slack, GitHub…), DeepSeek V4 Pro | Pi 21/30 vs OpenCode 19/30; coste por éxito 0,078 vs 0,119 USD. En tests posteriores con otros modelos empatan. No son tareas de código; un test tenía distinto reasoning/proveedor | Media, un solo publicador |
| **BetterClaw** | 2026-11-25 | Overhead fijo del primer request, instalaciones limpias | Pi ~1.350 tokens vs OpenCode ~7.200 (5,3×). OpenCode baja a ~5.500 al desactivar automatizaciones/denegar tools. Medición con tokenizer, no factura real | Media, contenido comercial |
| **Orbi** | 2026-11-03 | Mismo modelo (DeepSeek V4.1 Flash), 28+12 ejecuciones headless | Pi ~1.548 tokens de entrada vs OpenCode ~5.376 + 446 de título; 2,3–3,9× menos input. Todas las ejecuciones pasaron. Orbi está construido sobre Pi | Media-baja, sesgo de vendor |
| **aictrl** | 2026-10-21 | Overhead headless en contenedores limpios; no mide éxito de tarea | Pi 154 MiB de pico vs OpenCode 424 MiB; imagen 108 vs 818 MiB; primera respuesta 522 vs 926 ms; tarea corta 6.074 vs 21.489 tokens | Media-baja, vendor propio |
| **rajshah4 harness-benchmark** | 2026-08-24 | 8 tareas, GLM-5.2, mismo entorno | Todos 8/8; Pi 678 s y 0,3345 USD vs OpenCode 838,6 s y 0,5711 USD; Pi 573k vs 1.234k tokens de contexto | Baja-media, muestra pequeña |
| **OpenBench** | 2026-07 | 15 tareas, 4 modelos, varios harnesses | DeepSeek V4 Flash: Pi 85% vs OpenCode 64%; el ranking cambia por modelo; Pi frugal en tokens pero no dominante | Media-baja, experimental |
| **MLPal** | 2026-08-13 | 5 harnesses, Opus-5, 7 tareas, 2 repeticiones | Todos resuelven todo (70/70); Pi es de los más baratos/rápidos en tiempo y tokens. Ejecutado por autores de Yodex | Baja, conflicto de interés |

Datos de `Terminal-Bench 2.1`: el top 10 lo ocupan Codex, Claude Code, Terminus,
Cursor y mini-SWE-agent. Que Pi no aparezca ahí no demuestra que sea peor: el
leaderboard no es exhaustivo y depende de qué se envíe. Sirve solo para descartar
la idea de que Pi sea el líder absoluto del benchmark.

## Dónde Pi gana de verdad

- **Overhead fijo por turno**: 4 tools (`read`, `write`, `edit`, `bash`) frente a
  los 12 de OpenCode. Varios estudios independientes coinciden en que el prompt y
  los esquemas de tools de Pi son bastante más pequeños. El orden de magnitud
  varía (1,3k–4,2k tokens en Pi según configuración/contexto; 4,9k–7,2k en
  OpenCode), pero la dirección es consistente.
- **Coste y tokens totales**: sobre todo en tareas cortas y con modelos locales o
  ventanas pequeñas. HarnessTax, Composio, Orbi, aictrl y rajshah4 apuntan a lo
  mismo: Pi suele gastar menos por tarea y a veces termina antes.
- **Arranque y huella**: los benchmarks de contenedor dan a Pi menos memoria pico y
  menos imagen que OpenCode; nuestras mediciones locales dan 68 MB por proceso RPC
  frente a 90 MB de `opencode serve` (pero eso ignora que Pi RPC necesita un
  proceso por sesión).
- **Interfaz mínima**: Pi no arrastra plan mode, subagentes, LSP ni el resto de
  tools de OpenCode. Eso es una ventaja de coste y una desventaja de capacidades.

## Dónde el caso "Pi tiene muy buenos resultados" se queda corto

- **Corrección**: el efecto del harness es pequeño comparado con el modelo. En
  HarnessTax, ±2% en SWE-bench Lite y ±5% en Terminal-Bench. En Red Hat y NVIDIA
  hay filas donde OpenCode gana a Pi por 6–9 puntos con el mismo modelo. La
  conclusión honesta es "Pi es competitivo", no "Pi acierta más".
- **Dependencia del modelo**: Red Hat lo dice explícitamente: el ranking de
  harnesses cambia según el modelo. Con Qwen3.6-27B gana Pi; con GPT-OSS-120B y
  Nemotron-120B gana OpenCode. Un resultado de un solo modelo no se generaliza.
- **Muestras y metodología**: muchos tests son 8–30 tareas, una o tres
  repeticiones, con intervalos de confianza amplios. HarnessTax avisa de que sus
  intervalos de éxito rondan 25–35 puntos; las diferencias pequeñas de ranking no
  son hallazgos.
- **Publicadores con interés**: Orbi está construido sobre Pi; aictrl vende su
  propio CLI; MLPal lo ejecutan los autores de Yodex; BetterClaw y Tensorlake son
  contenido comercial. No los descarto, pero no valen como prueba independiente.
- **Tareas que no son código**: Composio mide flujos con apps y MCPs, no cambios
  en un repositorio. Que Pi haga mejor tool-use no implica que escriba mejor código
  en el repo de un usuario.
- **El Pi de los benchmarks no es el Pi embebido**: los tests usan Pi nativo, con
  su prompt y sus 4 tools, normalmente sin permisos interactivos ni las skills,
  MCPs y agentes de OpenTemplates. Al integrarlo en la app se añaden instrucciones,
  tools y gates; el overhead y el comportamiento cambian.
- **Números que no se pueden mezclar**: BetterClaw mide el primer request con
  `o200k`; Orbi usa tokens del proveedor; aictrl usa estimaciones y una campaña con
  contexto distinto; HarnessTax usa coste con precios fijos. Los totales de "Pi
  1.350 vs OpenCode 7.200" y "Pi 1.548 vs OpenCode 5.822" no son intercambiables,
  aunque la dirección coincida.

## Comparativas directas Pi vs OpenCode

Si se exige que el estudio incluya a los dos, la evidencia queda así:

| Modelo / tareas | Pi | OpenCode | Lectura |
|---|---:|---:|---|
| Qwen3.6-27B / RH SWE-bench (Go) | 46,8% | 44,0% | Pi +2,8 |
| GPT-OSS-120B / RH SWE-bench | 23,0% | 29,4% | OpenCode +6,4 |
| Nemotron-120B / RH SWE-bench | 21,6% | 30,8% | OpenCode +9,2 |
| Nemotron / SWE-bench Pro | 46,92 | 41,04 | Pi +5,9 |
| Nemotron / Terminal-Bench 2.1 | 48,31 | 55,06 | OpenCode +6,75 |
| DeepSeek V4 Pro / Composio (30 tareas de tools) | 21/30 | 19/30 | Pi +2 tareas; luego empatan con otros modelos |
| DeepSeek V4 Flash / Tensorlake (30 tareas) | 20/30 | 14/30 | Pi +6 tareas; muestra pequeña y blog comercial |
| GLM-5.2 / 8 tareas | 8/8 | 8/8 | Empate en acierto; Pi más barato/rápido |

No hay una base sólida para decir "Pi acierta más que OpenCode". Lo que sí hay es
una base sólida para decir "Pi suele costar menos y usar menos contexto, y su
acierto es del mismo orden".

## Por qué los números parecen contradecirse

- **Overhead fijo vs total**: el primer request no predice el coste de una tarea
  larga; el `read` de ficheros y el número de turnos pesan más al final.
- **Tools declaradas vs tools usadas**: OpenCode puede reducir su overhead con
  reglas de denegación (Orbi: 5.376 → 2.017 tokens). El "5×" es del default, no
  una ley del motor.
- **Prompt caching**: un prefijo grande y estable puede abaratar mucho las
  repeticiones. Pi tiene menos prefijo, pero a veces pierde cache; OpenCode puede
  tener mejor porcentaje de acierto de caché y aun así procesar más tokens.
- **Contexto inyectado**: AGENTS.md, skills, MCPs y el mensaje inicial cambian el
  total. Un Pi con muchas skills/MCPs no se parece al Pi de 4 tools del benchmark.
- **Modelo y proveedor**: mismo nombre de modelo, distinto proveedor, reasoning o
  cuantización cambia los resultados. Varios estudios lo admiten.
- **Definición de éxito**: tests ocultos, rúbricas, jueces y checkers no son
  equivalentes; una tarea "resuelta" en un benchmark de tools no es un PR válido.

## Qué significa para OpenTemplates

- **No hay evidencia de que Pi mejore la corrección de nuestras tareas.** Lo
  probable es que la diferencia quede dentro del ruido o dependa del modelo.
- **Sí hay evidencia de que Pi reduce coste/contexto**, sobre todo si cada template
  acumula muchas skills, MCPs e instrucciones. Ese es el argumento a medir, más
  que los MB de RAM.
- **OpenCode puede acercarse** configurando un agente lean, denegando tools que no
  se usan y evitando el prompt de título. Nuestros perfiles ya seleccionan MCPs y
  skills; falta medir cuánto de los ~7k tokens es unavoidable y cuánto es default.
- **El Pi embebido no será el Pi del benchmark**: la app añade permisos, agentes,
  historial, índice de sesiones y su propio prompt. Si se integra, hay que volver a
  medir, no heredar los números de fuera.
- **La comparación correcta es por tarea y por coste**, no por "quién gana". Un
  harness que acierta 1 punto más pero cuesta 2× puede no compensar; uno que
  acierta 6 puntos menos tampoco se justifica por ahorrar tokens.

## Experimento propuesto

Para validarlo en nuestro caso, sin depender de blogs:

1. Elegir 12–20 tareas reales del repo (issues/features) con tests ocultos o
   verificación reproducible.
2. Mismo modelo y proveedor, mismo esfuerzo de razonamiento, mismas skills/MCPs y
   mismas reglas de permisos.
3. Cuatro brazos: OpenCode estándar; OpenCode con agente lean (4 tools); Pi nativo;
   Pi con el conjunto de tools/extensiones que necesitaría la app.
4. Medir por tarea y por repetición: acierto, tokens de entrada/salida/caché,
   coste, turnos, tool calls, tiempo hasta primera respuesta, tiempo total y
   memoria.
5. Criterio de decisión: Pi debe mejorar coste/tiempo de forma clara **sin bajar**
   el acierto más de lo que el equipo acepte, y sin perder permisos, sesiones
   múltiples ni el resto del harness que usa la app.

Sin ese experimento, lo único defendible es: **Pi tiene buenos resultados de
eficiencia y resultados de corrección competitivos, no superiores de forma
general; y los datos directos contra OpenCode son mixtos.**

## Fuentes

- HarnessTax (UC Berkeley Sky Lab + Arena), 2026-09-16:
  <https://harnesstax.github.io/> · <https://arena.ai/blog/coding-agents-harness-tax>
- Red Hat, RH SWE-bench, 2026-10-21:
  <https://next.redhat.com/2026/10/21/red-hat-enterprise-specific-benchmarks-for-coding-agents-swe-bench>
- NVIDIA Nemotron, evaluación de harnesses:
  <https://docs.nvidia.com/nemotron/latest/nemotron/super35/evaluate.html>
- Composio, 2026-08-21:
  <https://composio.dev/content/pi-vs-opencode>
- BetterClaw, 2026-11-25:
  <https://www.betterclaw.io/blog/pi-vs-opencode>
- Orbi, 2026-11-03:
  <https://orbi.build/blog/pi-coding-agent-vs-opencode>
- aictrl, 2026-10-21:
  <https://aictrl.dev/blog/headless-coding-agent-cli-benchmark>
- rajshah4 harness-benchmark, 2026-08-24:
  <https://github.com/rajshah4/harness-benchmark/blob/main/results/short-suite.md>
- OpenBench, 2026-07:
  <https://minghinmatthewlam.github.io/openbench/analysis-2026-07.html>
- MLPal, 2026-08-13:
  <https://mlpal.ai/research/five-harness-panel-opus5>
- Terminal-Bench 2.1:
  <https://www.tbench.ai/>
