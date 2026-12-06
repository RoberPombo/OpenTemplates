# Modelo de perfiles, proyectos y workspaces

> El código ya usa **perfil** (`profile`) en tipos, comandos y persistencia. Los
> datos anteriores (`templates.json`, `templates/`, `template.lock.json`,
> `templateId`) se migran al arrancar y siguen leyéndose como fallback.

## Idea

Seis piezas declarativas y dos instancias:

- **Proyecto**: uno o más repos con una raíz común. Un repo suelto es un proyecto de
  un solo repo; un multirepo es un proyecto cuya raíz los contiene.
- **Repositorio**: proyecto git añadido a la app, con su remoto y rama principal.
- **Base del worktree**: lo que el proceso opencode carga en esa carpeta: MCPs,
  skills, plugins e instrucciones (la capa del worktree del AGENTS.md combinado).
  Se siembra desde un perfil al crear el worktree y, a partir de ahí, es suya.
- **Perfil** (hoy `template`): preset de rol. Define agentes, modelo y el recorte
  de skills/MCPs por agente. No abre contexto propio ni cambia la base del
  worktree cuando se elige en una sesión.
- **Huella de contexto**: valor derivado de la carpeta del worktree, su base y el
  AGENTS.md combinado. Identifica exactamente lo que opencode carga en un
  servidor. No se edita.
- **Workspace**: frente de trabajo sobre un proyecto: carpeta, rama, modo e issue.
  Su base es la del worktree.
- **Sesión**: el trabajador concreto. Elige perfil (rol) y agente dentro de la
  base del worktree, y aporta su brief.

El repo nunca elige el perfil. El mismo repo puede tener sesiones de backend,
frontend y métricas con perfiles distintos, todas sobre la base del worktree.

## Regla de aislamiento

Un servidor opencode por **worktree**. La huella incluye la carpeta del worktree,
su base (MCPs, skills, plugins e instrucciones) y el AGENTS.md combinado. Varias
sesiones y roles del mismo worktree comparten servidor y DB.

| Cambia… | ¿Servidor nuevo? |
|---|---|
| Perfil, agente, modelo o recorte de skills/MCPs por agente | No: se recarga en caliente |
| Worktree | Sí: su carpeta entra en la huella |
| MCPs, skills o plugins de la base | Sí (cambia la huella) |
| Instrucciones del worktree o AGENTS.md del repo | Sí (cambia la huella) |
| Otro repo sin raíz común | Sí |

Casos concretos:

- Coordinador y varios trabajadores del mismo worktree → un servidor.
- Backend y frontend que solo difieren en lo que ven → un servidor, dos agentes.
- Backend con Postgres y un rol que no lo usa → el MCP sigue conectado en la base,
  pero el agente lo deniega y el modelo no ve sus tools.
- Varias ramas del mismo repo → un worktree por rama, un servidor por worktree.
- Un multirepo con raíz y dos targets → tres worktrees, tres servidores como
  máximo (raíz + cada target), nunca uno por paso ni por rol.

El superset vive en la base del worktree y cada agente recorta lo que ve con
permisos (`skill` y `<server>_*`). Así se evita el ruido de tools en el modelo sin
multiplicar procesos.

## Qué entra en la huella

| Capa | Contenido | ¿En la huella? | Dónde vive |
|---|---|---|---|
| Base del worktree | MCPs, plugins, allowlist de skills, AGENTS.md combinado (global + worktree + repo + issue) | **Sí** | config dir del contexto |
| Rol | agentes (prompt, modelo, permisos propios) y recorte por agente (skills y MCPs que ve) | No | `agents/` y `agents` de la config |
| Brief | Objetivo de la sesión, issue, notas | No | Sesión |

`huella = sha256(json normalizado)` de la capa base **más la carpeta del worktree**
(no el checkout principal), incluido el texto materializado del AGENTS.md y del
`profile.lock.json`. El **modelo y el recorte por agente no entran**: se eligen por
sesión, se recargan en caliente y no cambian lo que opencode carga al arrancar.
El algoritmo se versiona (`huella-v1`) para poder invalidar todo al cambiar el
formato.

Corolario: las instrucciones específicas de rol van en el **prompt del agente**,
nunca en las instrucciones del worktree. Lo que comparten todos los roles del
worktree (hechos, rama, acuerdos, restricciones) va en la capa del worktree.

## Anatomía de un perfil

Un perfil ya no es la base del contexto: es el preset que la siembra y el rol que
se elige por sesión.

```
<appdata>/profiles/<profile-id>/
├── profile.json
├── AGENTS.md                  # se copia a la base al crear el worktree
├── agents/<id>.md             # roles: prompt, modelo, tools, permisos
├── commands/<id>.md           # prompts propios
├── skills/<id>/SKILL.md       # skills propias
├── plugins/<id>.ts            # hooks/herramientas propias
└── mcps.json                  # MCPs propios (opcional)
```

```jsonc
{
  "id": "backend",
  "name": "Backend",
  "description": "API, tests y revisión",
  "version": 4,
  "agents": ["reviewer", "planner"],        // de la biblioteca global
  "skills": ["testing", "clean-architecture"],
  "mcps": ["context-mode", "postgres"],
  "commands": ["review", "release"],
  "plugins": ["guard"],
  "model": "anthropic/claude-sonnet-5-5",
  "tools": { "bash": true },
  "permissions": [],
  "agentFilters": {
    "reviewer": { "skills": ["clean-architecture"], "mcps": [] },
    "planner": { "skills": [], "mcps": [] }
  }
}
```

- `skills` y `mcps` son la semilla de la base del worktree; después de crearlo,
  editarlos aquí no cambia ese worktree hasta «Reaplicar perfil».
- `agentFilters` recorta por agente lo que ve el modelo. `null` o ausente = toda
  la base. Se escribe como reglas `deny` en la config del contexto; no cambia la
  huella ni abre otro servidor. El recorte es por **id de agente**: si dos perfiles
  del mismo worktree definen el mismo agente con recortes distintos, gana el
  último rol que arrancó. Mantén un agente por rol.
- La **biblioteca global** son los MCPs, skills, agentes, comandos y plugins que
  ya existen en `~/.config/opencode`. El perfil selecciona de ahí y puede añadir
  los suyos. No se duplica lo instalado; los assets propios viven en su carpeta.

## Materialización por huella

```
<appdata>/contexts/<huella>/
├── xdg/opencode/
│   ├── opencode.json          # base del worktree + recorte por agente
│   ├── AGENTS.md              # combinado: global + worktree + repo + issue
│   ├── agents/                # symlinks: unión de agentes de los roles usados
│   ├── commands/              # symlinks: globales + perfiles
│   └── plugins/               # symlinks de los plugins seleccionados
├── opencode.db                # sesiones de este worktree
├── profile.lock.json          # base congelada: MCPs, skills, plugins, agentes, instrucciones
└── logs/server.log            # stdout/stderr, sin password
```

- El contexto se crea una vez por worktree; todas sus sesiones lo reutilizan.
- `profile.lock.json` en `workspaces/<id>/` (o en `.runner/` de la feature) es la
  base congelada. Editar la base o las instrucciones cambia la huella; la DB del
  contexto anterior se copia al nuevo para conservar las sesiones.
- Elegir otro perfil en una sesión no reescribe la base: solo suma sus agentes,
  comandos, plugins y filtros al lock y recarga la config. La huella no cambia.
- «Reaplicar perfil» vuelve a tomar MCPs y skills del perfil, pero conserva las
  instrucciones del worktree y los agentes que hayan sumado otros roles.
- Si cambia la base o las instrucciones, el contexto es nuevo: las sesiones vivas
  siguen en el anterior hasta reiniciar; las nuevas van al nuevo con la DB copiada.

## Repos e instrucciones

- Los AGENTS.md del repo (raíz y anidados, sin `node_modules`/`.git`) se escanean y
  se combinan en el AGENTS.md base, en orden padre → hijo. Por eso el contenido del
  repo forma parte de la huella.
- Excepción, multirepo con submódulos: solo entra el AGENTS.md de la raíz. Ese
  texto remite al del subrepo, que se lee ya en ejecución; los hijos no se combinan
  ni cambian la huella. Ver `docs/modelo-features.md`.
- Si el workspace nace de una issue, se escribe `ISSUE.md` en la carpeta del
  proyecto y se referencia desde el AGENTS.md combinado.
- **Instrucciones del worktree**: capa propia entre las globales y las del repo.
  Se editan en Ajustes → Perfil → «Instrucciones del worktree» y sirven para los
  hechos y reglas de ese worktree, no para un rol concreto.
- **Feature**: `feature.instructions` es la capa común que se escribe en la base de
  todos sus worktrees (raíz y targets). Se edita en la vista de la feature y se
  aplica al reiniciar el coordinador o el paso.
- **Multirepo**: si hay raíz común, un solo proyecto y un solo `cwd` por worktree;
  las sesiones seleccionan qué subcarpetas entran en su brief. Si no hay raíz
  común, un proyecto por repo y servidores separados.
- **Worktrees**: se crean con `git worktree add`; cada uno tiene su contexto, su
  DB y sus instrucciones. Dos worktrees del mismo repo ya no comparten servidor.

## Flujo de creación

1. Añadir repo o proyecto.
2. Elegir modo: principal, worktree o desde issue.
3. Nombre, rama y brief.
4. Elegir perfil para sembrar la base y agente por defecto (el de ajustes).
5. Al abrir la primera sesión, materializar la huella y arrancar el servidor del
   worktree.
6. Abrir otra sesión con otro rol: si su base ya está en el lock, comparte el
   servidor; solo se suman sus agentes y filtros.

## UI

- **Proyectos**: repos, raíz, rama principal.
- **Perfiles**: lista y editor (agentes, skills, MCPs, prompts, plugins, modelo,
  permisos, recorte por agente y AGENTS.md que siembra la base).
- **Workspaces**: lista agrupada por proyecto, estado live/parado y sesiones dentro.
  La cabecera elige rol; varias sesiones del mismo worktree comparten servidor.
- **Ajustes del workspace**: base (MCPs y skills), instrucciones del worktree,
  modelo, issue y reaplicar. La base es del worktree; el rol no la cambia.
- **Perfiles/roles**: el recorte por agente se edita en «Qué ve cada agente»; sin
  tocar nada, el agente hereda toda la base.

## Persistencia

```
<appdata>/repos.json
<appdata>/profiles.json        # manifiestos; assets en profiles/<id>/
<appdata>/workspaces.json      # projectId, repoId, modo, path, rama, issue, defaultProfileId
<appdata>/workspaces/<id>/profile.lock.json   # base del worktree
<appdata>/features/<id>/.runner/profile.lock.json              # base de la raíz
<appdata>/features/<id>/.runner/targets/<target>/profile.lock.json  # base de cada target
<appdata>/contexts/<huella>/   # config materializada, lock, DB y logs
```

## Migración desde el modelo anterior

1. `templates.json` → `profiles.json`; el manifiesto se mantiene y se le añade
   `agentFilters`.
2. `workspace.templateId` → `defaultProfileId`; `template.lock.json` →
   `profile.lock.json`.
3. Al arrancar, cada workspace usa su `profile.lock.json` como base. Si no existe,
   se siembra desde su perfil.
4. La huella pasa de la raíz del repo a la carpeta del worktree. Al cambiar, la DB
   del contexto anterior se copia al nuevo; las sesiones no se pierden.
5. Las features usan una base por worktree (raíz y cada target). La base antigua
   por paso se descarta y se siembra desde el perfil del primer paso del target.

## Fases

1. Huella y store de contextos (`contexts/<huella>`), reutilización y reinicio
   limpio. Entregado.
2. Perfiles: CRUD sobre `profiles.json`, renombrado desde templates y modelo fuera
   de la huella. Entregado.
3. Proyectos y repos: agrupación y raíz. Entregado.
4. Workspaces sin perfil obligatorio. Entregado.
5. Sesión con perfil y agente; servidor por huella. Entregado.
6. Worktrees e issues. Entregado.
7. AGENTS.md combinado y reaplicar perfil. Entregado; ahora incluye la capa del
   worktree.
8. UI de contextos activos, GC manual y suspensión. Entregado.
9. Base por worktree, un servidor por worktree y recorte por agente. Entregado.

## Decisiones

Cerradas:

1. El perfil se asocia a la **sesión** (rol); no al repo ni al worktree.
2. El aislamiento se mide por **huella** y la huella es del **worktree**. Varios
   roles del mismo worktree comparten servidor.
3. El rol fino (prompt, modelo, permisos y recorte) es un **agente** dentro de la
   base del worktree.
4. La base (MCPs, skills, plugins e instrucciones) es del worktree, no del perfil.
5. El superset de la base se recorta por agente con permisos; el MCP sigue
   conectado pero sus tools no se anuncian al modelo del rol que no las usa.
6. Huella congelada por contexto y reaplicación explícita; la DB se migra cuando
   cambia la huella.

Abiertas:

1. Instrucciones de repo por directorio en vez de combinarlas: permitiría compartir
   contexto entre repos del mismo stack; descubrir AGENTS.md del proyecto está sin
   verificar con `OPENCODE_DISABLE_PROJECT_CONFIG`.
2. Recolección automática de contextos sin dueños. La suspensión de contextos
   inactivos ya está entregada y conserva dueños; el GC sigue siendo manual.
3. GitLab como segundo proveedor de issues.
4. Editor de la base y de las instrucciones por target dentro del panel de feature.
