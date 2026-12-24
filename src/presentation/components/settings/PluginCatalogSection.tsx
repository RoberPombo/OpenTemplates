/**
 * Ajustes → Biblioteca → Catálogo de plugins.
 *
 * Lista la fuente integrada y las fuentes JSON añadidas, escanea una fuente bajo
 * demanda e instala los package specs elegidos en `plugins` de la config global
 * de opencode. No descarga ni ejecuta código desde la app: opencode resuelve el
 * paquete al arrancar. La escritura en Rust conserva copia del JSONC.
 */
import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { useAppContext } from "../../context/AppContext";
import { errorText } from "../../../domain/shared";
import { ExternalLink } from "../ExternalLink";
import {
  installedPluginCatalogIds,
  pluginCatalogInstallLabel,
  searchPluginCatalogEntries,
  type PluginCatalogEntry,
  type PluginCatalogSource,
  type PluginInstallResult,
} from "../../../domain/catalog/pluginCatalog";

const EMPTY_DRAFT = { name: "", url: "" };

type Props = {
  /** Recarga la biblioteca para que los plugins nuevos aparezcan sin reiniciar. */
  onLibraryChanged?: () => void | Promise<void>;
  /** Reinicia el workspace activo; si falta, solo se muestra el aviso. */
  onRestartWorkspace?: () => Promise<void> | void;
};

export function PluginCatalogSection({ onLibraryChanged, onRestartWorkspace }: Props) {
  const root = useAppContext();
  const [sources, setSources] = useState<PluginCatalogSource[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [entries, setEntries] = useState<PluginCatalogEntry[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState(EMPTY_DRAFT);
  const [showAdd, setShowAdd] = useState(false);
  const [busy, setBusy] = useState<"fuente" | "escaneo" | "instalacion" | "reinicio" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<PluginInstallResult[]>([]);
  const [installNotice, setInstallNotice] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [restartNeeded, setRestartNeeded] = useState(false);

  const current = sources.find((source) => source.id === selectedId) ?? sources[0] ?? null;
  const visibleEntries = useMemo(
    () => searchPluginCatalogEntries(entries, query),
    [entries, query],
  );
  const installedIds = useMemo(() => installedPluginCatalogIds(entries), [entries]);
  const chosen = entries.filter((entry) => selected.has(entry.id));

  const loadSources = useCallback(async () => {
    try {
      const items = await root.pluginCatalog.sources();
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

  function resetDetail() {
    setEntries([]);
    setSelected(new Set());
    setResults([]);
    setInstallNotice(null);
    setRestartNeeded(false);
  }

  async function addSource(event: FormEvent) {
    event.preventDefault();
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const result = await root.provideAddPluginCatalogSource().execute(sources, draft);
      setSources(result.sources);
      setSelectedId(result.source.id);
      resetDetail();
      setDraft(EMPTY_DRAFT);
      setShowAdd(false);
      setNotice(`Fuente «${result.source.name}» añadida. Pulsa Escanear para ver sus plugins.`);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function removeSource(source: PluginCatalogSource) {
    if (
      !(await root.confirm.confirm(
        `¿Quitar la fuente «${source.name}» del catálogo? Los plugins ya instalados no se tocan.`,
        { title: "Quitar fuente", confirmLabel: "Quitar", tone: "danger" },
      ))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await root.provideRemovePluginCatalogSource().execute(sources, source.id);
      setSources(next);
      if (source.id === current?.id) resetDetail();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function restoreDefaults() {
    if (
      !(await root.confirm.confirm(
        "¿Restaurar el catálogo integrado? Se quitarán las fuentes añadidas, pero ningún plugin instalado se borra.",
        { title: "Restaurar catálogo", confirmLabel: "Restaurar" },
      ))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await root.provideRestoreDefaultPluginCatalogSources().execute();
      setSources(next);
      setSelectedId(null);
      resetDetail();
      setNotice("Catálogo restaurado a la fuente integrada.");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function scan(source: PluginCatalogSource) {
    setBusy("escaneo");
    setError(null);
    setNotice(null);
    setResults([]);
    setInstallNotice(null);
    setRestartNeeded(false);
    try {
      const found = await root.provideScanPluginCatalogSource().execute(source);
      setEntries(found);
      setSelected(new Set());
      setNotice(
        found.length === 0
          ? "La fuente no trae ningún plugin."
          : `${found.length} plugin${found.length === 1 ? "" : "s"} encontrado${found.length === 1 ? "" : "s"}.`,
      );
    } catch (err) {
      setEntries([]);
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  function selectSource(source: PluginCatalogSource) {
    setSelectedId(source.id);
    resetDetail();
    setQuery("");
    setShowAdd(false);
    setError(null);
    setNotice(null);
  }

  function toggleEntry(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function installSelected() {
    if (chosen.length === 0 || !current) return;
    setBusy("instalacion");
    setError(null);
    setNotice(null);
    setInstallNotice(null);
    try {
      const alreadyInstalled = chosen.filter((entry) => entry.installed);
      let policy: "skip" | "overwrite" = "skip";
      if (alreadyInstalled.length > 0) {
        const overwrite = await root.confirm.confirm(
          `${alreadyInstalled.length} plugin${alreadyInstalled.length === 1 ? "" : "s"} ya están en la config global de opencode. ¿Sobrescribirlos? Si cancelas, se omiten y solo se instalan los nuevos.`,
          { title: "Plugins ya instalados", confirmLabel: "Sobrescribir" },
        );
        policy = overwrite ? "overwrite" : "skip";
      }
      const outcome = await root.provideInstallCatalogPlugins().execute(chosen, policy);
      setResults(outcome.results);
      setInstallNotice(outcome.notice);
      const copied = outcome.results.some(
        (result) => result.status === "installed" || result.status === "overwritten",
      );
      if (copied) {
        setRestartNeeded(true);
        try {
          await onLibraryChanged?.();
        } catch {
          // La instalación ya terminó; un fallo al refrescar no la invalida.
        }
        try {
          const refreshed = await root.provideScanPluginCatalogSource().execute(current);
          setEntries(refreshed);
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

  async function restartWorkspace() {
    if (!onRestartWorkspace) return;
    setBusy("reinicio");
    setError(null);
    try {
      await onRestartWorkspace();
      setRestartNeeded(false);
      setNotice("Workspace reiniciado: opencode descargará y cargará los plugins instalados.");
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  const sourceLabel = (source: PluginCatalogSource) => source.url ?? "listado integrado";
  const openLink = (url: string) => {
    void root.preview.openExternal(url);
  };
  const sourceUrl = current?.url ?? null;

  return (
    <div className="settings-split">
      <aside className="settings-list">
        <div className="settings-list-head">
          <div className="section-head">
            <h3>Catálogo de plugins</h3>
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
              Añadir fuente…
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
              No hay fuentes. Añade una URL con un catálogo JSON o restaura la integrada.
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
                <h3>Añadir fuente</h3>
                <span className="muted">catálogo JSON</span>
              </div>
              <p className="muted small-text">
                La URL debe devolver <code>{`{ "version": 1, "plugins": [...] }`}</code>. Se
                descarga una vez por escaneo, con timeout de 15 s y límite de 1 MB.
              </p>
            </div>
            <label className="field">
              <span>URL del catálogo</span>
              <input
                className="text-input"
                value={draft.url}
                placeholder="https://example.com/plugin-catalog.json"
                aria-label="URL de la fuente de plugins"
                onChange={(event) => setDraft((prev) => ({ ...prev, url: event.target.value }))}
              />
            </label>
            <label className="field">
              <span>Nombre (opcional)</span>
              <input
                className="text-input"
                value={draft.name}
                placeholder="Si se deja vacío, se usa el host"
                aria-label="Nombre de la fuente"
                onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))}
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
              <span>Fuente</span>
              <strong>
                {sourceUrl ? (
                  <ExternalLink
                    url={sourceUrl}
                    onClick={(event) => {
                      event.preventDefault();
                      openLink(sourceUrl);
                    }}
                  >
                    {sourceUrl}
                  </ExternalLink>
                ) : (
                  "listado integrado"
                )}
              </strong>
              <span>Destino</span>
              <strong>
                <code>~/.config/opencode/opencode.json(c)</code>
              </strong>
              <span>Descarga</span>
              <strong>opencode resuelve los paquetes al arrancar</strong>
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
                  : entries.length > 0
                    ? "Volver a escanear"
                    : "Escanear"}
              </button>
              <input
                className="text-input"
                value={query}
                placeholder="Buscar plugin"
                aria-label="Buscar plugin en el catálogo"
                onChange={(event) => setQuery(event.target.value)}
              />
            </div>

            <div className="warning-box">
              Los plugins ejecutan código de terceros dentro de opencode. Instala solo paquetes en
              los que confíes; este catálogo no audita su contenido.
            </div>

            {error && <div className="inline-error">{error}</div>}
            {notice && <p className="muted small-text">{notice}</p>}

            <div className="check-list compact catalog-skill-list">
              {visibleEntries.length === 0 && entries.length > 0 && (
                <p className="muted small-text settings-list-empty">
                  Ningún plugin coincide con la búsqueda.
                </p>
              )}
              {visibleEntries.length === 0 && entries.length === 0 && (
                <p className="muted small-text settings-list-empty">
                  Pulsa Escanear para leer el catálogo y ver sus plugins.
                </p>
              )}
              {visibleEntries.map((entry) => {
                const checked = selected.has(entry.id);
                return (
                  <label key={entry.id} className={`check ${checked ? "on" : ""}`}>
                    <input
                      type="checkbox"
                      checked={checked}
                      aria-label={entry.name}
                      onChange={() => toggleEntry(entry.id)}
                    />
                    <span className="check-main">
                      <span className="check-title">
                        {entry.name}
                        {installedIds.has(entry.id) && (
                          <span className="tool-chip on">instalado</span>
                        )}
                      </span>
                      <span className="check-sub">{entry.description || "Sin descripción."}</span>
                      <span className="check-sub">
                        <code>{entry.packageSpec}</code>
                      </span>
                      {entry.categories.length > 0 && (
                        <span className="check-sub">{entry.categories.join(" · ")}</span>
                      )}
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
                  : `Instalar seleccionados (${chosen.length})`}
              </button>
              <span className="muted small-text">
                Destino: <code>~/.config/opencode</code>
              </span>
            </div>

            {installNotice && <div className="warning-box">{installNotice}</div>}

            {results.length > 0 && (
              <output
                className={
                  results.some((result) => result.status === "error") ? "warning-box" : "ok-box"
                }
              >
                {results.map((result) => (
                  <span key={result.id} className="catalog-result-line">
                    <strong>{result.id}</strong>: {pluginCatalogInstallLabel(result)}
                    {result.message ? ` — ${result.message}` : ""}
                  </span>
                ))}
              </output>
            )}

            {restartNeeded && (
              <div className="ok-box">
                <p>
                  Los plugins ya están en la config global. El contexto del workspace se calculó con
                  el catálogo anterior: hay que reiniciarlo para que opencode descargue y cargue los
                  paquetes.
                </p>
                {onRestartWorkspace ? (
                  <button
                    className="primary small"
                    type="button"
                    onClick={() => void restartWorkspace()}
                    disabled={busy !== null}
                  >
                    {busy === "reinicio" ? "Reiniciando…" : "Reiniciar workspace"}
                  </button>
                ) : (
                  <p className="muted small-text">
                    No hay un workspace activo; se cargarán al arrancar el siguiente.
                  </p>
                )}
              </div>
            )}
          </>
        ) : (
          <p className="muted">Selecciona o añade una fuente para ver sus plugins.</p>
        )}
      </div>
    </div>
  );
}
