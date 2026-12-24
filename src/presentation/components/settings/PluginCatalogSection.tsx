/**
 * Ajustes → Biblioteca → Catálogo de plugins.
 *
 * Lista la fuente integrada y las fuentes JSON añadidas, escanea una fuente bajo
 * demanda e instala los package specs elegidos en `plugins` de la config global
 * de opencode. No descarga ni ejecuta código desde la app: opencode resuelve el
 * paquete al arrancar. La escritura en Rust conserva copia del JSONC.
 */
import { useCallback } from "react";
import { useAppContext } from "../../context/AppContext";
import { ExternalLink } from "../ExternalLink";
import { useCatalogSection } from "../../hooks/useCatalogSection";
import {
  installedPluginCatalogIds,
  pluginCatalogInstallLabel,
  searchPluginCatalogEntries,
  type PluginCatalogDraft,
  type PluginCatalogEntry,
  type PluginCatalogSource,
  type PluginInstallResult,
} from "../../../domain/catalog/pluginCatalog";
import {
  CatalogAddSourceForm,
  CatalogDetailHeader,
  CatalogEntryList,
  CatalogInstallResults,
  CatalogInstallRow,
  CatalogRestartBox,
  CatalogScanRow,
  CatalogSourcesSidebar,
  CatalogSplitLayout,
} from "./CatalogSectionParts";

const EMPTY_DRAFT: PluginCatalogDraft = { name: "", url: "" };

type Props = {
  /** Recarga la biblioteca para que los plugins nuevos aparezcan sin reiniciar. */
  onLibraryChanged?: () => void | Promise<void>;
  /** Reinicia el workspace activo; si falta, solo se muestra el aviso. */
  onRestartWorkspace?: () => Promise<void> | void;
};

export function PluginCatalogSection({ onLibraryChanged, onRestartWorkspace }: Props) {
  const root = useAppContext();
  const loadSources = useCallback(() => root.pluginCatalog.sources(), [root]);

  const catalog = useCatalogSection<
    PluginCatalogSource,
    PluginCatalogEntry,
    PluginCatalogDraft,
    PluginInstallResult
  >({
    loadSources,
    addSource: (sources, draft) => root.provideAddPluginCatalogSource().execute(sources, draft),
    removeSource: (sources, id) => root.provideRemovePluginCatalogSource().execute(sources, id),
    restoreDefaults: () => root.provideRestoreDefaultPluginCatalogSources().execute(),
    scan: (source) => root.provideScanPluginCatalogSource().execute(source),
    findEntries: searchPluginCatalogEntries,
    installedIds: installedPluginCatalogIds,
    isInstalled: (entry) => entry.installed,
    install: ({ chosen, policy }) => root.provideInstallCatalogPlugins().execute(chosen, policy),
    confirm: root.confirm,
    emptyDraft: EMPTY_DRAFT,
    onInstalled: onLibraryChanged,
    onRestartWorkspace,
    restartOnInstall: true,
    messages: {
      addNotice: (name) => `Fuente «${name}» añadida. Pulsa Escanear para ver sus plugins.`,
      removeQuestion: (source) =>
        `¿Quitar la fuente «${source.name}» del catálogo? Los plugins ya instalados no se tocan.`,
      restoreQuestion:
        "¿Restaurar el catálogo integrado? Se quitarán las fuentes añadidas, pero ningún plugin instalado se borra.",
      restoreNotice: "Catálogo restaurado a la fuente integrada.",
      scanEmptyNotice: "La fuente no trae ningún plugin.",
      scanCountNotice: (found) =>
        `${found} plugin${found === 1 ? "" : "s"} encontrado${found === 1 ? "" : "s"}.`,
      overwriteQuestion: (count) =>
        `${count} plugin${count === 1 ? "" : "s"} ya están en la config global de opencode. ¿Sobrescribirlos? Si cancelas, se omiten y solo se instalan los nuevos.`,
      overwriteTitle: "Plugins ya instalados",
      restartNotice: "Workspace reiniciado: opencode descargará y cargará los plugins instalados.",
    },
  });

  const sourceLabel = (source: PluginCatalogSource) => source.url ?? "listado integrado";
  const openLink = (url: string) => {
    void root.preview.openExternal(url);
  };
  const sourceUrl = catalog.current?.url ?? null;

  return (
    <CatalogSplitLayout
      sidebar={
        <CatalogSourcesSidebar
          title="Catálogo de plugins"
          addLabel="Añadir fuente…"
          sources={catalog.sources}
          current={catalog.current}
          sourceLabel={sourceLabel}
          emptyText="No hay fuentes. Añade una URL con un catálogo JSON o restaura la integrada."
          busy={catalog.busy}
          onAdd={catalog.openAdd}
          onRestore={() => void catalog.restoreDefaults()}
          onSelect={catalog.selectSource}
        />
      }
    >
      {catalog.showAdd ? (
        <CatalogAddSourceForm
          heading="Añadir fuente"
          badge="catálogo JSON"
          description={
            <>
              La URL debe devolver <code>{`{ "version": 1, "plugins": [...] }`}</code>. Se descarga
              una vez por escaneo, con timeout de 15 s y límite de 1 MB.
            </>
          }
          busy={catalog.busy}
          error={catalog.error}
          onSubmit={(event) => void catalog.addSource(event)}
          onCancel={catalog.cancelAdd}
        >
          <label className="field">
            <span>URL del catálogo</span>
            <input
              className="text-input"
              value={catalog.draft.url}
              placeholder="https://example.com/plugin-catalog.json"
              aria-label="URL de la fuente de plugins"
              onChange={(event) => catalog.updateDraft({ url: event.target.value })}
            />
          </label>
          <label className="field">
            <span>Nombre (opcional)</span>
            <input
              className="text-input"
              value={catalog.draft.name}
              placeholder="Si se deja vacío, se usa el host"
              aria-label="Nombre de la fuente"
              onChange={(event) => catalog.updateDraft({ name: event.target.value })}
            />
          </label>
        </CatalogAddSourceForm>
      ) : catalog.current ? (
        <>
          <CatalogDetailHeader
            name={catalog.current.name}
            subLabel={sourceLabel(catalog.current)}
            busy={catalog.busy}
            onRemove={() => {
              if (catalog.current) void catalog.removeSource(catalog.current);
            }}
          />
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

          <CatalogScanRow
            busy={catalog.busy}
            hasEntries={catalog.entries.length > 0}
            onScan={() => void catalog.scan(catalog.current!)}
            query={catalog.query}
            onQueryChange={catalog.setQuery}
            placeholder="Buscar plugin"
            searchLabel="Buscar plugin en el catálogo"
          />

          <div className="warning-box">
            Los plugins ejecutan código de terceros dentro de opencode. Instala solo paquetes en los
            que confíes; este catálogo no audita su contenido.
          </div>

          {catalog.error && <div className="inline-error">{catalog.error}</div>}
          {catalog.notice && <p className="muted small-text">{catalog.notice}</p>}

          <CatalogEntryList
            entries={catalog.entries}
            visibleEntries={catalog.visibleEntries}
            selected={catalog.selected}
            onToggle={catalog.toggleEntry}
            emptySearchText="Ningún plugin coincide con la búsqueda."
            emptyInitialText="Pulsa Escanear para leer el catálogo y ver sus plugins."
          >
            {(entry) => (
              <>
                <span className="check-title">
                  {entry.name}
                  {catalog.installedIds.has(entry.id) && (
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
              </>
            )}
          </CatalogEntryList>

          <CatalogInstallRow
            busy={catalog.busy}
            count={catalog.chosen.length}
            label={(count) => `Instalar seleccionados (${count})`}
            onInstall={() => void catalog.installSelected()}
          >
            ~/.config/opencode
          </CatalogInstallRow>

          {catalog.installNotice && <div className="warning-box">{catalog.installNotice}</div>}

          <CatalogInstallResults results={catalog.results} label={pluginCatalogInstallLabel} />

          {catalog.restartNeeded && (
            <CatalogRestartBox
              message="Los plugins ya están en la config global. El contexto del workspace se calculó con el catálogo anterior: hay que reiniciarlo para que opencode descargue y cargue los paquetes."
              busy={catalog.busy}
              canRestart={Boolean(onRestartWorkspace)}
              onRestart={() => void catalog.restartWorkspace()}
            />
          )}
        </>
      ) : (
        <p className="muted">Selecciona o añade una fuente para ver sus plugins.</p>
      )}
    </CatalogSplitLayout>
  );
}
