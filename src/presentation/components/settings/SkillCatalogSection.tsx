/**
 * Ajustes → Biblioteca → Catálogo de skills.
 *
 * Lista las fuentes Git (tres por defecto y las añadidas), escanea una fuente
 * bajo demanda y permite instalar sus skills en la biblioteca global de
 * opencode. No ejecuta nada del repo: el trabajo de clonar y copiar vive en
 * Rust con sus propios límites.
 */
import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { useAppContext } from "../../context/AppContext";
import { errorText } from "../../../domain/shared";
import { ExternalLink } from "../ExternalLink";
import {
  catalogGithubUrl,
  catalogInstallLabel,
  installedCatalogSkillIds,
  searchCatalogSkills,
  type CatalogInstallResult,
  type CatalogSkill,
  type SkillCatalogSource,
} from "../../../domain/catalog/skillCatalog";

const EMPTY_DRAFT = { name: "", repo: "", subpath: "" };

type Props = {
  /** Recarga la biblioteca para que la skill aparezca sin reiniciar. */
  onLibraryChanged?: () => void | Promise<void>;
};

export function SkillCatalogSection({ onLibraryChanged }: Props) {
  const root = useAppContext();
  const [sources, setSources] = useState<SkillCatalogSource[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [skills, setSkills] = useState<CatalogSkill[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState(EMPTY_DRAFT);
  const [showAdd, setShowAdd] = useState(false);
  const [busy, setBusy] = useState<"fuente" | "escaneo" | "instalacion" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<CatalogInstallResult[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  const current = sources.find((source) => source.id === selectedId) ?? sources[0] ?? null;
  const visibleSkills = useMemo(() => searchCatalogSkills(skills, query), [skills, query]);
  const installedIds = useMemo(() => installedCatalogSkillIds(skills), [skills]);
  const chosen = skills.filter((skill) => selected.has(skill.id));

  const loadSources = useCallback(async () => {
    try {
      const items = await root.skillCatalog.sources();
      setSources(items);
      setSelectedId((prev) => (prev && items.some((item) => item.id === prev) ? prev : null));
    } catch (err) {
      setError(errorText(err));
    }
  }, [root]);

  useEffect(() => {
    // oxlint-disable-next-line react/set-state-in-effect -- carga asíncrona de fuentes
    void loadSources();
  }, [loadSources]);

  async function addSource(event: FormEvent) {
    event.preventDefault();
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const result = await root.provideAddSkillCatalogSource().execute(sources, draft);
      setSources(result.sources);
      setSelectedId(result.source.id);
      setSkills([]);
      setSelected(new Set());
      setResults([]);
      setDraft(EMPTY_DRAFT);
      setShowAdd(false);
      setNotice(`Fuente «${result.source.name}» añadida. Pulsa Escanear para ver sus skills.`);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function removeSource(source: SkillCatalogSource) {
    if (
      !(await root.confirm.confirm(
        `¿Quitar la fuente «${source.name}» del catálogo? Las skills ya instaladas no se tocan.`,
        { title: "Quitar fuente", confirmLabel: "Quitar", tone: "danger" },
      ))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await root.provideRemoveSkillCatalogSource().execute(sources, source.id);
      setSources(next);
      if (source.id === current?.id) {
        setSkills([]);
        setSelected(new Set());
        setResults([]);
      }
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function restoreDefaults() {
    if (
      !(await root.confirm.confirm(
        "¿Restaurar las fuentes por defecto? Se quitarán las fuentes añadidas, pero ninguna skill instalada se borra.",
        { title: "Restaurar catálogo", confirmLabel: "Restaurar" },
      ))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await root.provideRestoreDefaultSkillCatalogSources().execute();
      setSources(next);
      setSelectedId(null);
      setSkills([]);
      setSelected(new Set());
      setResults([]);
      setNotice("Catálogo restaurado a las fuentes por defecto.");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function scan(source: SkillCatalogSource) {
    setBusy("escaneo");
    setError(null);
    setNotice(null);
    setResults([]);
    try {
      const found = await root.provideScanSkillCatalogSource().execute(source);
      setSkills(found);
      setSelected(new Set());
      setNotice(
        found.length === 0
          ? "No se encontró ningún SKILL.md en esa fuente."
          : `${found.length} skill${found.length === 1 ? "" : "s"} encontrada${found.length === 1 ? "" : "s"}.`,
      );
    } catch (err) {
      setSkills([]);
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  function selectSource(source: SkillCatalogSource) {
    setSelectedId(source.id);
    setSkills([]);
    setSelected(new Set());
    setResults([]);
    setQuery("");
    setShowAdd(false);
    setError(null);
    setNotice(null);
  }

  function toggleSkill(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function installSelected() {
    if (!current || chosen.length === 0) return;
    setBusy("instalacion");
    setError(null);
    setNotice(null);
    try {
      const alreadyInstalled = chosen.filter((skill) => skill.installed);
      let policy: "skip" | "overwrite" = "skip";
      if (alreadyInstalled.length > 0) {
        const overwrite = await root.confirm.confirm(
          `${alreadyInstalled.length} skill${alreadyInstalled.length === 1 ? "" : "s"} ya están en ~/.config/opencode/skills. ¿Sobrescribirlas? Si cancelas, se omiten y solo se instalan las nuevas.`,
          { title: "Skills ya instaladas", confirmLabel: "Sobrescribir" },
        );
        policy = overwrite ? "overwrite" : "skip";
      }
      const outcome = await root.provideInstallCatalogSkills().execute(
        current,
        chosen.map((skill) => skill.subpath),
        policy,
      );
      setResults(outcome);
      const copied = outcome.some(
        (result) => result.status === "installed" || result.status === "overwritten",
      );
      if (copied) {
        try {
          await onLibraryChanged?.();
        } catch {
          // La instalación ya terminó; un fallo al refrescar no la invalida.
        }
        try {
          const refreshed = await root.provideScanSkillCatalogSource().execute(current);
          setSkills(refreshed);
          setSelected(new Set());
        } catch {
          // El listado se actualizará al volver a escanear.
        }
      }
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  const githubUrl = current ? catalogGithubUrl(current.repo, current.subpath) : null;
  const sourceLabel = (source: SkillCatalogSource) =>
    source.subpath ? `${source.repo} · ${source.subpath}` : source.repo;

  return (
    <div className="settings-split">
      <aside className="settings-list">
        <div className="settings-list-head">
          <div className="section-head">
            <h3>Catálogo de skills</h3>
            <span className="muted">{sources.length} fuentes</span>
          </div>
          <div className="row">
            <button
              type="button"
              className="ghost small"
              onClick={() => {
                setShowAdd(true);
                setError(null);
                setNotice(null);
              }}
              disabled={busy !== null}
            >
              Añadir repositorio…
            </button>
            <button
              type="button"
              className="ghost small"
              onClick={() => void restoreDefaults()}
              disabled={busy !== null}
            >
              Restaurar
            </button>
          </div>
        </div>
        <div className="settings-list-scroll">
          {sources.length === 0 && (
            <p className="muted small-text settings-list-empty">
              No hay fuentes. Añade un repositorio Git con skills o restaura las de por defecto.
            </p>
          )}
          {sources.map((source) => (
            <button
              key={source.id}
              type="button"
              className={`settings-list-item ${current?.id === source.id ? "selected" : ""}`}
              aria-label={`${source.name} · ${sourceLabel(source)}`}
              onClick={() => selectSource(source)}
            >
              <span className="settings-list-main">
                <span className="settings-list-title">{source.name}</span>
                <span className="settings-list-sub">{sourceLabel(source)}</span>
              </span>
            </button>
          ))}
        </div>
      </aside>

      <div className="settings-detail">
        {showAdd ? (
          <form className="settings-pane" onSubmit={(event) => void addSource(event)}>
            <div className="settings-section-head">
              <div className="section-head">
                <h3>Añadir repositorio</h3>
                <span className="muted">fuente Git</span>
              </div>
              <p className="muted small-text">
                Se clona en superficial y se buscan carpetas con <code>SKILL.md</code>. El repo solo
                se lee; nunca se ejecuta su contenido.
              </p>
            </div>
            <label className="field">
              <span>Repositorio</span>
              <input
                className="text-input"
                value={draft.repo}
                placeholder="owner/repo o https://github.com/owner/repo"
                aria-label="Repositorio del catálogo"
                onChange={(event) => setDraft((prev) => ({ ...prev, repo: event.target.value }))}
              />
            </label>
            <label className="field">
              <span>Nombre (opcional)</span>
              <input
                className="text-input"
                value={draft.name}
                placeholder="Si se deja vacío, se usa el nombre del repo"
                aria-label="Nombre de la fuente"
                onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))}
              />
            </label>
            <label className="field">
              <span>Subcarpeta (opcional)</span>
              <input
                className="text-input"
                value={draft.subpath}
                placeholder="p. ej. skills"
                aria-label="Subcarpeta de la fuente"
                onChange={(event) => setDraft((prev) => ({ ...prev, subpath: event.target.value }))}
              />
            </label>
            {error && <div className="inline-error">{error}</div>}
            <div className="row">
              <button className="primary" type="submit" disabled={busy !== null}>
                {busy === "fuente" ? "Guardando…" : "Añadir fuente"}
              </button>
              <button
                className="ghost"
                type="button"
                onClick={() => {
                  setShowAdd(false);
                  setError(null);
                }}
              >
                Cancelar
              </button>
            </div>
          </form>
        ) : current ? (
          <>
            <div className="settings-detail-head">
              <div>
                <h3>{current.name}</h3>
                <p className="muted small-text">{sourceLabel(current)}</p>
              </div>
              <button
                type="button"
                className="ghost small"
                onClick={() => void removeSource(current)}
                disabled={busy !== null}
              >
                Quitar
              </button>
            </div>
            <div className="settings-meta-grid">
              <span>Repositorio</span>
              <strong>{current.repo}</strong>
              <span>Subcarpeta</span>
              <strong>{current.subpath ?? "raíz"}</strong>
              <span>Enlace</span>
              <strong>
                {githubUrl ? (
                  <ExternalLink
                    url={githubUrl}
                    onClick={(event) => {
                      event.preventDefault();
                      void root.preview.openExternal(githubUrl);
                    }}
                  >
                    Ver en GitHub
                  </ExternalLink>
                ) : (
                  "no disponible"
                )}
              </strong>
            </div>

            <div className="row">
              <button
                className="primary small"
                type="button"
                onClick={() => void scan(current)}
                disabled={busy !== null}
              >
                {busy === "escaneo"
                  ? "Escaneando…"
                  : skills.length > 0
                    ? "Volver a escanear"
                    : "Escanear"}
              </button>
              <input
                className="text-input"
                value={query}
                placeholder="Buscar skill"
                aria-label="Buscar skill en el catálogo"
                onChange={(event) => setQuery(event.target.value)}
              />
            </div>

            {error && <div className="inline-error">{error}</div>}
            {notice && <p className="muted small-text">{notice}</p>}

            <div className="check-list compact catalog-skill-list">
              {visibleSkills.length === 0 && skills.length > 0 && (
                <p className="muted small-text settings-list-empty">
                  Ninguna skill coincide con la búsqueda.
                </p>
              )}
              {visibleSkills.length === 0 && skills.length === 0 && (
                <p className="muted small-text settings-list-empty">
                  Pulsa Escanear para clonar el repo y buscar sus skills.
                </p>
              )}
              {visibleSkills.map((skill) => {
                const checked = selected.has(skill.id);
                return (
                  <label key={skill.id} className={`check ${checked ? "on" : ""}`}>
                    <input
                      type="checkbox"
                      checked={checked}
                      aria-label={skill.name}
                      onChange={() => toggleSkill(skill.id)}
                    />
                    <span className="check-main">
                      <span className="check-title">
                        {skill.name}
                        {installedIds.has(skill.id) && (
                          <span className="tool-chip on">instalada</span>
                        )}
                      </span>
                      <span className="check-sub">{skill.description || "Sin descripción."}</span>
                      <span className="check-sub">{skill.subpath}</span>
                    </span>
                  </label>
                );
              })}
            </div>

            <div className="row">
              <button
                className="primary"
                type="button"
                onClick={() => void installSelected()}
                disabled={busy !== null || chosen.length === 0}
              >
                {busy === "instalacion"
                  ? "Instalando…"
                  : `Instalar seleccionadas (${chosen.length})`}
              </button>
              <span className="muted small-text">
                Destino: <code>~/.config/opencode/skills</code>
              </span>
            </div>

            {results.length > 0 && (
              <output
                className={
                  results.some((result) => result.status === "error") ? "warning-box" : "ok-box"
                }
              >
                {results.map((result) => (
                  <span key={result.id} className="catalog-result-line">
                    <strong>{result.id}</strong>: {catalogInstallLabel(result)}
                    {result.message ? ` — ${result.message}` : ""}
                  </span>
                ))}
              </output>
            )}
          </>
        ) : (
          <p className="muted">Selecciona o añade una fuente para ver sus skills.</p>
        )}
      </div>
    </div>
  );
}
