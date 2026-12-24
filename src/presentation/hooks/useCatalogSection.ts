/**
 * Estado y acciones compartidos por los catálogos de la biblioteca (MCPs,
 * skills y plugins): carga de fuentes, añadir/quitar/restaurar, escaneo bajo
 * demanda, selección de entradas e instalación con confirmación de
 * sobrescritura. Cada sección aporta su gateway y sus textos propios.
 */
import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { errorText } from "../../domain/shared";
import type { ConfirmDialog } from "../../domain/repositories/Dialogs";

export type CatalogBusy = "fuente" | "escaneo" | "instalacion" | "reinicio" | null;

export type CatalogInstallResultLike = {
  id: string;
  status: string;
  message?: string | null;
};

export type CatalogInstallOutcome<Result> = {
  results: Result[];
  notice?: string | null;
};

export type CatalogSourceLike = {
  id: string;
  name: string;
};

export type CatalogEntryLike = {
  id: string;
  name: string;
};

export type CatalogSectionMessages<Source> = {
  addNotice: (name: string) => string;
  removeQuestion: (source: Source) => string;
  restoreQuestion: string;
  restoreNotice: string;
  scanEmptyNotice: string;
  scanCountNotice: (found: number) => string;
  overwriteQuestion: (count: number) => string;
  overwriteTitle: string;
  restartNotice: string;
};

export type CatalogSectionAdapter<
  Source extends CatalogSourceLike,
  Entry extends CatalogEntryLike,
  Draft extends object,
  Result extends CatalogInstallResultLike,
> = {
  loadSources: () => Promise<Source[]>;
  addSource: (sources: Source[], draft: Draft) => Promise<{ source: Source; sources: Source[] }>;
  removeSource: (sources: Source[], id: string) => Promise<Source[]>;
  restoreDefaults: () => Promise<Source[]>;
  scan: (source: Source) => Promise<Entry[]>;
  findEntries: (entries: Entry[], query: string) => Entry[];
  installedIds: (entries: Entry[]) => Set<string>;
  isInstalled: (entry: Entry) => boolean;
  install: (args: {
    current: Source;
    chosen: Entry[];
    policy: "skip" | "overwrite";
  }) => Promise<CatalogInstallOutcome<Result>>;
  confirm: ConfirmDialog;
  emptyDraft: Draft;
  messages: CatalogSectionMessages<Source>;
  onInstalled?: () => void | Promise<void>;
  /** Se llama tras una instalación efectiva antes de refrescar el listado. */
  afterInstall?: () => void;
  /** Se llama tras un escaneo correcto (p. ej. para limpiar tokens). */
  afterScan?: () => void;
  /** Marca que el workspace debe reiniciarse tras instalar (MCPs/plugins). */
  restartOnInstall?: boolean;
  onRestartWorkspace?: () => Promise<void> | void;
};

export function useCatalogSection<
  Source extends CatalogSourceLike,
  Entry extends CatalogEntryLike,
  Draft extends object,
  Result extends CatalogInstallResultLike,
>(adapter: CatalogSectionAdapter<Source, Entry, Draft, Result>) {
  const { confirm, messages, emptyDraft } = adapter;
  const { findEntries, installedIds, isInstalled, loadSources: fetchSources } = adapter;

  const [sources, setSources] = useState<Source[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState<Draft>(emptyDraft);
  const [showAdd, setShowAdd] = useState(false);
  const [busy, setBusy] = useState<CatalogBusy>(null);
  const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<Result[]>([]);
  const [installNotice, setInstallNotice] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [restartNeeded, setRestartNeeded] = useState(false);

  const current = sources.find((source) => source.id === selectedId) ?? sources[0] ?? null;
  const visibleEntries = useMemo(() => findEntries(entries, query), [entries, findEntries, query]);
  const installed = useMemo(() => installedIds(entries), [entries, installedIds]);
  const chosen = entries.filter((entry) => selected.has(entry.id));

  const loadSources = useCallback(async () => {
    try {
      const items = await fetchSources();
      setSources(items);
      setSelectedId((prev) => (prev && items.some((item) => item.id === prev) ? prev : null));
    } catch (err) {
      setError(errorText(err));
    }
  }, [fetchSources]);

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

  function openAdd() {
    setShowAdd(true);
    setError(null);
    setNotice(null);
  }

  function cancelAdd() {
    setShowAdd(false);
    setError(null);
  }

  function updateDraft(patch: Partial<Draft>) {
    setDraft((prev) => ({ ...prev, ...patch }));
  }

  async function addSource(event: FormEvent) {
    event.preventDefault();
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const result = await adapter.addSource(sources, draft);
      setSources(result.sources);
      setSelectedId(result.source.id);
      resetDetail();
      setDraft(emptyDraft);
      setShowAdd(false);
      setNotice(messages.addNotice(result.source.name));
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function removeSource(source: Source) {
    if (
      !(await confirm.confirm(messages.removeQuestion(source), {
        title: "Quitar fuente",
        confirmLabel: "Quitar",
        tone: "danger",
      }))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await adapter.removeSource(sources, source.id);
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
      !(await confirm.confirm(messages.restoreQuestion, {
        title: "Restaurar catálogo",
        confirmLabel: "Restaurar",
      }))
    ) {
      return;
    }
    setBusy("fuente");
    setError(null);
    setNotice(null);
    try {
      const next = await adapter.restoreDefaults();
      setSources(next);
      setSelectedId(null);
      resetDetail();
      setNotice(messages.restoreNotice);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  async function scan(source: Source) {
    setBusy("escaneo");
    setError(null);
    setNotice(null);
    setResults([]);
    setInstallNotice(null);
    setRestartNeeded(false);
    try {
      const found = await adapter.scan(source);
      setEntries(found);
      setSelected(new Set());
      adapter.afterScan?.();
      setNotice(
        found.length === 0 ? messages.scanEmptyNotice : messages.scanCountNotice(found.length),
      );
    } catch (err) {
      setEntries([]);
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  function selectSource(source: Source) {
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
    if (!current || chosen.length === 0) return;
    setBusy("instalacion");
    setError(null);
    setNotice(null);
    setInstallNotice(null);
    try {
      const alreadyInstalled = chosen.filter(isInstalled);
      let policy: "skip" | "overwrite" = "skip";
      if (alreadyInstalled.length > 0) {
        const overwrite = await confirm.confirm(
          messages.overwriteQuestion(alreadyInstalled.length),
          {
            title: messages.overwriteTitle,
            confirmLabel: "Sobrescribir",
          },
        );
        policy = overwrite ? "overwrite" : "skip";
      }
      const outcome = await adapter.install({ current, chosen, policy });
      setResults(outcome.results);
      setInstallNotice(outcome.notice ?? null);
      const copied = outcome.results.some(
        (result) => result.status === "installed" || result.status === "overwritten",
      );
      if (copied) {
        adapter.afterInstall?.();
        if (adapter.restartOnInstall) setRestartNeeded(true);
        try {
          await adapter.onInstalled?.();
        } catch {
          // La instalación ya terminó; un fallo al refrescar no la invalida.
        }
        try {
          const refreshed = await adapter.scan(current);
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
    if (!adapter.onRestartWorkspace) return;
    setBusy("reinicio");
    setError(null);
    try {
      await adapter.onRestartWorkspace();
      setRestartNeeded(false);
      setNotice(messages.restartNotice);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(null);
    }
  }

  return {
    sources,
    current,
    entries,
    visibleEntries,
    installedIds: installed,
    chosen,
    selected,
    query,
    setQuery,
    draft,
    updateDraft,
    showAdd,
    busy,
    error,
    results,
    installNotice,
    notice,
    restartNeeded,
    openAdd,
    cancelAdd,
    addSource,
    removeSource,
    restoreDefaults,
    scan,
    selectSource,
    toggleEntry,
    installSelected,
    restartWorkspace,
  };
}

export type CatalogSectionController<
  Source extends CatalogSourceLike,
  Entry extends CatalogEntryLike,
  Draft extends object,
  Result extends CatalogInstallResultLike,
> = ReturnType<typeof useCatalogSection<Source, Entry, Draft, Result>>;
