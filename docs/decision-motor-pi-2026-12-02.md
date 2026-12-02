# Decisión: mantener opencode como motor (2026-12-02)

Fecha: 2026-12-02 · OpenTemplates 0.2.2 · Pi 1.7.0 · opencode 2.4.2

## Decisión

OpenTemplates mantiene **opencode** como motor. No se sustituye por Pi ni se
ofrece motor elegible por workspace. Los análisis que sustentan la decisión están
archivados:

- [`analisis-pi-como-motor-2026-11-30.md`](archivo/analisis-pi-como-motor-2026-11-30.md)
- [`validacion-comparativas-pi-opencode-2026-11-30.md`](archivo/validacion-comparativas-pi-opencode-2026-11-30.md)

## Por qué

- **Pi no es un reemplazo directo**: no ofrece servidor multi-sesión; permisos,
  agentes, MCP en caliente, PTY, ficheros/VCS, consumo e historial tendrían que
  construirse en la app o en extensiones. La estimación de paridad es de 4–6 meses
  de una persona senior, sin contar la migración del historial.
- **La ventaja medida es pequeña**: 68 MB PSS en reposo frente a 90 MB de
  `opencode serve`, y arranca 0,12 s más lento. Con varias sesiones por contexto,
  Pi RPC cuesta 68 MB por sesión y el SDK de Pi iguala a opencode.
- **Los benchmarks no justifican un cambio por corrección**: Pi destaca en
  eficiencia (tokens y coste) y es competitivo en corrección, no superior. Las
  comparativas directas con OpenCode son mixtas y dependen del modelo.
- **El ahorro real de memoria está en suspender contextos inactivos**, no en
  cambiar de motor.

## Cuándo se revisa

Solo si se cumple alguna condición:

- el producto pivota a Pi-first (extensiones, terminal, harness mínimo) y acepta
  construir las capacidades de workspace que hoy delega;
- la dependencia de opencode se considera un riesgo de negocio y se acepta el
  coste de migración y mantenimiento doble;
- hay usuarios concretos que piden Pi y el coste se recupera con producto.

Antes de comprometer nada, el análisis propone un **spike de 2 semanas** (prompt,
streaming, abort, permisos, coste y 3 sesiones concurrentes) y, como opción
barata, exportar los perfiles a un `agent-dir` de Pi sin chat integrado
(1–3 semanas).

## Alcance

Análisis de solo lectura: no se modificó código de producto. Las mediciones son de
esta máquina (Linux/Wayland) y sirven como orden de magnitud, no como benchmark.
