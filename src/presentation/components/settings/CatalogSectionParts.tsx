/**
 * Piezas de presentación compartidas por los catálogos de la biblioteca:
 * lista de fuentes, formulario de alta, cabecera de detalle, fila de escaneo,
 * listado de entradas, resultados y aviso de reinicio. Las secciones solo
 * aportan sus campos, metadatos y el render de cada entrada.
 */
import type { FormEvent, ReactNode } from "react";
import type {
  CatalogBusy,
  CatalogEntryLike,
  CatalogInstallResultLike,
  CatalogSourceLike,
} from "../../hooks/useCatalogSection";

type SidebarProps<Source extends CatalogSourceLike> = {
  title: string;
  addLabel: string;
  sources: Source[];
  current: Source | null;
  sourceLabel: (source: Source) => string;
  emptyText: string;
  busy: CatalogBusy;
  onAdd: () => void;
  onRestore: () => void;
  onSelect: (source: Source) => void;
};

export function CatalogSourcesSidebar<Source extends CatalogSourceLike>({
  title,
  addLabel,
  sources,
  current,
  sourceLabel,
  emptyText,
  busy,
  onAdd,
  onRestore,
  onSelect,
}: SidebarProps<Source>) {
  return (
    <aside className="settings-list">
      <div className="settings-list-head">
        <div className="section-head">
          <h3>{title}</h3>
          <span className="muted">{sources.length} fuentes</span>
        </div>
        <div className="row">
          <button type="button" className="ghost small" onClick={onAdd} disabled={busy !== null}>
            {addLabel}
          </button>
          <button
            type="button"
            className="ghost small"
            onClick={onRestore}
            disabled={busy !== null}
          >
            Restaurar
          </button>
        </div>
      </div>
      <div className="settings-list-scroll">
        {sources.length === 0 && (
          <p className="muted small-text settings-list-empty">{emptyText}</p>
        )}
        {sources.map((source) => (
          <button
            key={source.id}
            type="button"
            className={`settings-list-item ${current?.id === source.id ? "selected" : ""}`}
            aria-label={`${source.name} · ${sourceLabel(source)}`}
            onClick={() => onSelect(source)}
          >
            <span className="settings-list-main">
              <span className="settings-list-title">{source.name}</span>
              <span className="settings-list-sub">{sourceLabel(source)}</span>
            </span>
          </button>
        ))}
      </div>
    </aside>
  );
}

export function CatalogAddSourceForm({
  heading,
  badge,
  description,
  busy,
  error,
  onSubmit,
  onCancel,
  children,
}: {
  heading: string;
  badge: string;
  description: ReactNode;
  busy: CatalogBusy;
  error: string | null;
  onSubmit: (event: FormEvent) => void;
  onCancel: () => void;
  children: ReactNode;
}) {
  return (
    <form className="settings-pane" onSubmit={onSubmit}>
      <div className="settings-section-head">
        <div className="section-head">
          <h3>{heading}</h3>
          <span className="muted">{badge}</span>
        </div>
        <p className="muted small-text">{description}</p>
      </div>
      {children}
      {error && <div className="inline-error">{error}</div>}
      <div className="row">
        <button className="primary" type="submit" disabled={busy !== null}>
          {busy === "fuente" ? "Guardando…" : "Añadir fuente"}
        </button>
        <button className="ghost" type="button" onClick={onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}

export function CatalogScanRow({
  busy,
  hasEntries,
  onScan,
  query,
  onQueryChange,
  placeholder,
  searchLabel,
}: {
  busy: CatalogBusy;
  hasEntries: boolean;
  onScan: () => void;
  query: string;
  onQueryChange: (value: string) => void;
  placeholder: string;
  searchLabel: string;
}) {
  return (
    <div className="row">
      <button className="primary small" type="button" onClick={onScan} disabled={busy !== null}>
        {busy === "escaneo" ? "Escaneando…" : hasEntries ? "Volver a escanear" : "Escanear"}
      </button>
      <input
        className="text-input"
        value={query}
        placeholder={placeholder}
        aria-label={searchLabel}
        onChange={(event) => onQueryChange(event.target.value)}
      />
    </div>
  );
}

export function CatalogEntryList<Entry extends CatalogEntryLike>({
  entries,
  visibleEntries,
  selected,
  onToggle,
  emptySearchText,
  emptyInitialText,
  children,
}: {
  entries: Entry[];
  visibleEntries: Entry[];
  selected: Set<string>;
  onToggle: (id: string) => void;
  emptySearchText: string;
  emptyInitialText: string;
  children: (entry: Entry, checked: boolean) => ReactNode;
}) {
  return (
    <div className="check-list compact catalog-skill-list">
      {visibleEntries.length === 0 && entries.length > 0 && (
        <p className="muted small-text settings-list-empty">{emptySearchText}</p>
      )}
      {visibleEntries.length === 0 && entries.length === 0 && (
        <p className="muted small-text settings-list-empty">{emptyInitialText}</p>
      )}
      {visibleEntries.map((entry) => {
        const checked = selected.has(entry.id);
        return (
          <label key={entry.id} className={`check ${checked ? "on" : ""}`}>
            <input
              type="checkbox"
              checked={checked}
              aria-label={entry.name}
              onChange={() => onToggle(entry.id)}
            />
            <span className="check-main">{children(entry, checked)}</span>
          </label>
        );
      })}
    </div>
  );
}

export function CatalogInstallRow({
  busy,
  count,
  label,
  onInstall,
  children,
}: {
  busy: CatalogBusy;
  count: number;
  label: (count: number) => string;
  onInstall: () => void;
  children: ReactNode;
}) {
  return (
    <div className="row">
      <button
        className="primary"
        type="button"
        onClick={onInstall}
        disabled={busy !== null || count === 0}
      >
        {busy === "instalacion" ? "Instalando…" : label(count)}
      </button>
      <span className="muted small-text">
        Destino: <code>{children}</code>
      </span>
    </div>
  );
}

export function CatalogInstallResults<Result extends CatalogInstallResultLike>({
  results,
  label,
}: {
  results: Result[];
  label: (result: Result) => string;
}) {
  if (results.length === 0) return null;
  return (
    <output
      className={results.some((result) => result.status === "error") ? "warning-box" : "ok-box"}
    >
      {results.map((result) => (
        <span key={result.id} className="catalog-result-line">
          <strong>{result.id}</strong>: {label(result)}
          {result.message ? ` — ${result.message}` : ""}
        </span>
      ))}
    </output>
  );
}

export function CatalogRestartBox({
  message,
  busy,
  canRestart,
  onRestart,
}: {
  message: string;
  busy: CatalogBusy;
  canRestart: boolean;
  onRestart: () => void;
}) {
  return (
    <div className="ok-box">
      <p>{message}</p>
      {canRestart ? (
        <button
          className="primary small"
          type="button"
          onClick={onRestart}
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
  );
}

export function CatalogSplitLayout({
  sidebar,
  children,
}: {
  sidebar: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="settings-split">
      {sidebar}
      <div className="settings-detail">{children}</div>
    </div>
  );
}

export function CatalogDetailHeader({
  name,
  subLabel,
  busy,
  onRemove,
}: {
  name: string;
  subLabel: string;
  busy: CatalogBusy;
  onRemove: () => void;
}) {
  return (
    <div className="settings-detail-head">
      <div>
        <h3>{name}</h3>
        <p className="muted small-text">{subLabel}</p>
      </div>
      <button type="button" className="ghost small" onClick={onRemove} disabled={busy !== null}>
        Quitar
      </button>
    </div>
  );
}
