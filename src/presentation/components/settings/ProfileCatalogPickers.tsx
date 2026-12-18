/**
 * Catálogos compactos dentro del editor de perfiles.
 *
 * Cada picker carga sus fuentes bajo demanda, escanea una fuente a petición y
 * deja elegir entradas del catálogo junto a las ya instaladas en la biblioteca.
 * Las skills y los MCPs se instalan al marcarlos (en la biblioteca global o en
 * la config de opencode); los plugins viajan como package spec del perfil.
 */
import { useCallback, useEffect, useMemo, useState } from "react";
import { useAppContext } from "../../context/AppContext";
import { errorText } from "../../../domain/shared";
import {
  searchCatalogSkills,
  type CatalogSkill,
  type SkillCatalogSource,
} from "../../../domain/catalog/skillCatalog";
import type { McpCatalogEntry, McpCatalogSource } from "../../../domain/catalog/mcpCatalog";
import type {
  PluginCatalogEntry,
  PluginCatalogSource,
} from "../../../domain/catalog/pluginCatalog";

function CatalogSourceBar({
  label,
  sources,
  sourceId,
  query,
  busy,
  scanLabel,
  onSelectSource,
  onQuery,
  onScan,
}: {
  label: string;
  sources: { id: string; name: string }[];
  sourceId: string | null;
  query: string;
  busy: boolean;
  scanLabel: string;
  onSelectSource: (id: string) => void;
  onQuery: (value: string) => void;
  onScan: () => void;
}) {
  return (
    <div className="catalog-picker-bar">
      <select
        className="text-input"
        aria-label={`Fuente del catálogo de ${label}`}
        value={sourceId ?? ""}
        disabled={busy || sources.length === 0}
        onChange={(event) => onSelectSource(event.target.value)}
      >
        {sources.length === 0 && <option value="">Sin fuentes</option>}
        {sources.map((source) => (
          <option key={source.id} value={source.id}>
            {source.name}
          </option>
        ))}
      </select>
      <input
        className="text-input"
        type="search"
        aria-label={`Buscar ${label} en el catálogo`}
        placeholder="Buscar…"
        value={query}
        disabled={busy}
        onChange={(event) => onQuery(event.target.value)}
      />
      <button type="button" className="ghost small" disabled={busy || !sourceId} onClick={onScan}>
        {busy ? "Escaneando…" : scanLabel}
      </button>
    </div>
  );
}

function useSources<T extends { id: string }>(loader: () => Promise<T[]>) {
  const [sources, setSources] = useState<T[]>([]);
  const [sourceId, setSourceId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const items = await loader();
      setSources(items);
      setSourceId((prev) =>
        prev && items.some((item) => item.id === prev) ? prev : (items[0]?.id ?? null),
      );
    } catch (err) {
      setError(errorText(err));
    }
  }, [loader]);

  useEffect(() => {
    // oxlint-disable-next-line react/set-state-in-effect -- carga asíncrona de fuentes
    void load();
  }, [load]);

  return { sources, sourceId, setSourceId, error, setError };
}

export function SkillCatalogPicker({
  selected,
  onChange,
  onInstalled,
}: {
  selected: string[];
  onChange: (ids: string[]) => void;
  onInstalled: () => void | Promise<void>;
}) {
  const root = useAppContext();
  const loadSources = useCallback(() => root.skillCatalog.sources(), [root]);
  const { sources, sourceId, setSourceId, error, setError } =
    useSources<SkillCatalogSource>(loadSources);
  const [skills, setSkills] = useState<CatalogSkill[]>([]);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const current = sources.find((source) => source.id === sourceId) ?? null;
  const visible = useMemo(() => searchCatalogSkills(skills, query), [skills, query]);

  function toggle(id: string) {
    onChange(selected.includes(id) ? selected.filter((item) => item !== id) : [...selected, id]);
  }

  async function scan() {
    if (!current) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      setSkills(await root.provideScanSkillCatalogSource().execute(current));
    } catch (err) {
      setSkills([]);
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function install(entry: CatalogSkill) {
    if (!current) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const results = await root
        .provideInstallCatalogSkills()
        .execute(current, [entry.subpath], "skip");
      const failed = results.find((result) => result.status === "error");
      if (failed) {
        setError(failed.message ?? `No se pudo instalar «${entry.name}».`);
        return;
      }
      setSkills((prev) =>
        prev.map((item) => (item.id === entry.id ? { ...item, installed: true } : item)),
      );
      if (!selected.includes(entry.id)) toggle(entry.id);
      await onInstalled();
      setNotice(`«${entry.name}» instalada y añadida al perfil.`);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="catalog-picker">
      <div className="section-head">
        <h4>Catálogo de skills</h4>
        <span className="muted">{selected.length} en el perfil</span>
      </div>
      <CatalogSourceBar
        label="skills"
        sources={sources}
        sourceId={sourceId}
        query={query}
        busy={busy}
        scanLabel="Escanear"
        onSelectSource={(id) => {
          setSourceId(id);
          setSkills([]);
          setQuery("");
        }}
        onQuery={setQuery}
        onScan={() => void scan()}
      />
      {skills.length === 0 && (
        <p className="muted small-text">
          Elige una fuente y pulsa Escanear para ver las skills que puedes instalar.
        </p>
      )}
      {visible.length > 0 && (
        <div className="check-list compact catalog-picker-list">
          {visible.map((entry) => {
            const checked = selected.includes(entry.id);
            return (
              <div key={entry.id} className={`check catalog-entry ${checked ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={checked}
                  aria-label={entry.name}
                  onChange={() => toggle(entry.id)}
                />
                <span className="check-main">
                  <span className="check-title">
                    {entry.name}
                    {entry.installed && <span className="tool-chip">instalada</span>}
                  </span>
                  <span className="check-sub">{entry.description || entry.subpath}</span>
                </span>
                {!entry.installed && (
                  <button
                    type="button"
                    className="ghost small"
                    disabled={busy}
                    onClick={() => void install(entry)}
                  >
                    Instalar
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {notice && <p className="muted small-text">{notice}</p>}
      {error && <p className="inline-error">{error}</p>}
    </div>
  );
}

function mcpSummary(config: Record<string, unknown>) {
  if (typeof config.url === "string") return config.url;
  if (Array.isArray(config.command)) return config.command.join(" ");
  return "";
}

function mcpNeedsToken(entry: McpCatalogEntry) {
  return entry.auth.type === "token" && !entry.auth.optional;
}

export function McpCatalogPicker({
  selected,
  onChange,
  onInstalled,
}: {
  selected: string[];
  onChange: (ids: string[]) => void;
  onInstalled: () => void | Promise<void>;
}) {
  const root = useAppContext();
  const loadSources = useCallback(() => root.mcpCatalog.sources(), [root]);
  const { sources, sourceId, setSourceId, error, setError } =
    useSources<McpCatalogSource>(loadSources);
  const [entries, setEntries] = useState<McpCatalogEntry[]>([]);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const current = sources.find((source) => source.id === sourceId) ?? null;
  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return entries;
    return entries.filter((entry) =>
      `${entry.id} ${entry.name} ${entry.description}`.toLowerCase().includes(needle),
    );
  }, [entries, query]);

  function toggle(id: string) {
    onChange(selected.includes(id) ? selected.filter((item) => item !== id) : [...selected, id]);
  }

  async function scan() {
    if (!current) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      setEntries(await root.provideScanMcpCatalogSource().execute(current));
    } catch (err) {
      setEntries([]);
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  async function install(entry: McpCatalogEntry) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const outcome = await root.provideInstallCatalogMcps().execute([entry], "skip", {});
      const failed = outcome.results.find((result) => result.status === "error");
      if (failed) {
        setError(failed.message ?? `No se pudo instalar «${entry.name}».`);
        return;
      }
      setEntries((prev) =>
        prev.map((item) => (item.id === entry.id ? { ...item, installed: true } : item)),
      );
      if (!selected.includes(entry.id)) toggle(entry.id);
      await onInstalled();
      setNotice(`«${entry.name}» instalado y añadido al perfil.`);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="catalog-picker">
      <div className="section-head">
        <h4>Catálogo de MCPs</h4>
        <span className="muted">{selected.length} en el perfil</span>
      </div>
      <CatalogSourceBar
        label="MCPs"
        sources={sources}
        sourceId={sourceId}
        query={query}
        busy={busy}
        scanLabel="Escanear"
        onSelectSource={(id) => {
          setSourceId(id);
          setEntries([]);
          setQuery("");
        }}
        onQuery={setQuery}
        onScan={() => void scan()}
      />
      {entries.length === 0 && (
        <p className="muted small-text">
          Elige una fuente y pulsa Escanear para ver los MCPs que puedes instalar.
        </p>
      )}
      {visible.length > 0 && (
        <div className="check-list compact catalog-picker-list">
          {visible.map((entry) => {
            const checked = selected.includes(entry.id);
            const needsToken = mcpNeedsToken(entry);
            return (
              <div key={entry.id} className={`check catalog-entry ${checked ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={checked}
                  aria-label={entry.name}
                  disabled={!entry.installed && needsToken}
                  onChange={() => toggle(entry.id)}
                />
                <span className="check-main">
                  <span className="check-title">
                    {entry.name}
                    {entry.installed && <span className="tool-chip">instalado</span>}
                  </span>
                  <span className="check-sub">{entry.description || mcpSummary(entry.config)}</span>
                  {!entry.installed && needsToken && (
                    <span className="check-sub">
                      Requiere token: instálalo desde Biblioteca → Catálogo de MCPs.
                    </span>
                  )}
                </span>
                {!entry.installed && !needsToken && (
                  <button
                    type="button"
                    className="ghost small"
                    disabled={busy}
                    onClick={() => void install(entry)}
                  >
                    Instalar
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {notice && <p className="muted small-text">{notice}</p>}
      {error && <p className="inline-error">{error}</p>}
    </div>
  );
}

export function PluginCatalogPicker({
  selected,
  onChange,
}: {
  selected: string[];
  onChange: (specs: string[]) => void;
}) {
  const root = useAppContext();
  const loadSources = useCallback(() => root.pluginCatalog.sources(), [root]);
  const { sources, sourceId, setSourceId, error, setError } =
    useSources<PluginCatalogSource>(loadSources);
  const [entries, setEntries] = useState<PluginCatalogEntry[]>([]);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);

  const current = sources.find((source) => source.id === sourceId) ?? null;
  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return entries;
    return entries.filter((entry) =>
      `${entry.id} ${entry.name} ${entry.description} ${entry.packageSpec}`
        .toLowerCase()
        .includes(needle),
    );
  }, [entries, query]);

  function toggle(spec: string) {
    onChange(
      selected.includes(spec) ? selected.filter((item) => item !== spec) : [...selected, spec],
    );
  }

  async function scan() {
    if (!current) return;
    setBusy(true);
    setError(null);
    try {
      setEntries(await root.provideScanPluginCatalogSource().execute(current));
    } catch (err) {
      setEntries([]);
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="catalog-picker">
      <div className="section-head">
        <h4>Catálogo de plugins</h4>
        <span className="muted">{selected.length} en el perfil</span>
      </div>
      <CatalogSourceBar
        label="plugins"
        sources={sources}
        sourceId={sourceId}
        query={query}
        busy={busy}
        scanLabel="Escanear"
        onSelectSource={(id) => {
          setSourceId(id);
          setEntries([]);
          setQuery("");
        }}
        onQuery={setQuery}
        onScan={() => void scan()}
      />
      {entries.length === 0 && (
        <p className="muted small-text">
          Elige una fuente y pulsa Escanear para ver los plugins que puedes añadir al perfil.
        </p>
      )}
      {visible.length > 0 && (
        <div className="check-list compact catalog-picker-list">
          {visible.map((entry) => {
            const checked = selected.includes(entry.packageSpec);
            return (
              <label key={entry.id} className={`check catalog-entry ${checked ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={checked}
                  aria-label={entry.name}
                  onChange={() => toggle(entry.packageSpec)}
                />
                <span className="check-main">
                  <span className="check-title">
                    {entry.name}
                    {entry.installed && <span className="tool-chip">global</span>}
                  </span>
                  <span className="check-sub">{entry.description || entry.packageSpec}</span>
                  <span className="check-sub">
                    <code>{entry.packageSpec}</code>
                  </span>
                </span>
              </label>
            );
          })}
        </div>
      )}
      {error && <p className="inline-error">{error}</p>}
    </div>
  );
}
