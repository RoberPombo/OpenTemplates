/**
 * Ajustes → Biblioteca → Catálogo de MCPs.
 *
 * Lista la fuente integrada y las fuentes JSON añadidas, escanea una fuente bajo
 * demanda e instala los servidores elegidos en la config global de opencode.
 * La descarga y la escritura viven en Rust con timeout, límite de tamaño y
 * copia de seguridad del JSONC.
 */
import { useCallback, useState } from "react";
import { useAppContext } from "../../context/AppContext";
import { ExternalLink } from "../ExternalLink";
import { useCatalogSection } from "../../hooks/useCatalogSection";
import {
  installedMcpCatalogIds,
  mcpCatalogAuthLabel,
  mcpCatalogEntryEndpoint,
  mcpCatalogInstallLabel,
  searchMcpCatalogEntries,
  type McpCatalogDraft,
  type McpCatalogEntry,
  type McpInstallResult,
  type McpCatalogSource,
} from "../../../domain/catalog/mcpCatalog";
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

const EMPTY_DRAFT: McpCatalogDraft = { name: "", url: "" };

type Props = {
  /** Recarga la biblioteca para que los MCPs nuevos aparezcan sin reiniciar. */
  onLibraryChanged?: () => void | Promise<void>;
  /** Reinicia el workspace activo; si falta, solo se muestra el aviso. */
  onRestartWorkspace?: () => Promise<void> | void;
};

export function McpCatalogSection({ onLibraryChanged, onRestartWorkspace }: Props) {
  const root = useAppContext();
  const [tokens, setTokens] = useState<Record<string, string>>({});
  const loadSources = useCallback(() => root.mcpCatalog.sources(), [root]);

  const catalog = useCatalogSection<
    McpCatalogSource,
    McpCatalogEntry,
    McpCatalogDraft,
    McpInstallResult
  >({
    loadSources,
    addSource: (sources, draft) => root.provideAddMcpCatalogSource().execute(sources, draft),
    removeSource: (sources, id) => root.provideRemoveMcpCatalogSource().execute(sources, id),
    restoreDefaults: () => root.provideRestoreDefaultMcpCatalogSources().execute(),
    scan: (source) => root.provideScanMcpCatalogSource().execute(source),
    findEntries: searchMcpCatalogEntries,
    installedIds: installedMcpCatalogIds,
    isInstalled: (entry) => entry.installed,
    install: ({ chosen, policy }) =>
      root.provideInstallCatalogMcps().execute(chosen, policy, tokens),
    confirm: root.confirm,
    emptyDraft: EMPTY_DRAFT,
    onInstalled: onLibraryChanged,
    onRestartWorkspace,
    restartOnInstall: true,
    afterInstall: () => setTokens({}),
    afterScan: () => setTokens({}),
    messages: {
      addNotice: (name) => `Fuente «${name}» añadida. Pulsa Escanear para ver sus MCPs.`,
      removeQuestion: (source) =>
        `¿Quitar la fuente «${source.name}» del catálogo? Los MCPs ya instalados no se tocan.`,
      restoreQuestion:
        "¿Restaurar el catálogo integrado? Se quitarán las fuentes añadidas, pero ningún MCP instalado se borra.",
      restoreNotice: "Catálogo restaurado a la fuente integrada.",
      scanEmptyNotice: "La fuente no trae ningún MCP.",
      scanCountNotice: (found) =>
        `${found} MCP${found === 1 ? "" : "s"} encontrado${found === 1 ? "" : "s"}.`,
      overwriteQuestion: (count) =>
        `${count} MCP${count === 1 ? "" : "s"} ya están en la config global de opencode. ¿Sobrescribirlos? Si cancelas, se omiten y solo se instalan los nuevos.`,
      overwriteTitle: "MCPs ya instalados",
      restartNotice: "Workspace reiniciado: opencode cargará los MCPs instalados.",
    },
  });

  const sourceLabel = (source: McpCatalogSource) => source.url ?? "listado integrado";
  const openLink = (url: string) => {
    void root.preview.openExternal(url);
  };
  const tokenEntries = catalog.chosen.filter((entry) => entry.auth.type === "token");

  return (
    <CatalogSplitLayout
      sidebar={
        <CatalogSourcesSidebar
          title="Catálogo de MCPs"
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
              La URL debe devolver <code>{`{ "version": 1, "mcps": [...] }`}</code>. Se descarga una
              vez por escaneo, con timeout de 15 s y límite de 1 MB.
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
              placeholder="https://example.com/mcp-catalog.json"
              aria-label="URL de la fuente de MCPs"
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
              {catalog.current.url ? (
                <ExternalLink
                  url={catalog.current.url}
                  onClick={(event) => {
                    event.preventDefault();
                    openLink(catalog.current!.url!);
                  }}
                >
                  {catalog.current.url}
                </ExternalLink>
              ) : (
                "listado integrado"
              )}
            </strong>
            <span>Destino</span>
            <strong>
              <code>~/.config/opencode/opencode.json(c)</code>
            </strong>
            <span>Auth</span>
            <strong>none y token por header; OAuth no entra en este corte</strong>
          </div>

          <CatalogScanRow
            busy={catalog.busy}
            hasEntries={catalog.entries.length > 0}
            onScan={() => void catalog.scan(catalog.current!)}
            query={catalog.query}
            onQueryChange={catalog.setQuery}
            placeholder="Buscar MCP"
            searchLabel="Buscar MCP en el catálogo"
          />

          {catalog.error && <div className="inline-error">{catalog.error}</div>}
          {catalog.notice && <p className="muted small-text">{catalog.notice}</p>}

          <CatalogEntryList
            entries={catalog.entries}
            visibleEntries={catalog.visibleEntries}
            selected={catalog.selected}
            onToggle={catalog.toggleEntry}
            emptySearchText="Ningún MCP coincide con la búsqueda."
            emptyInitialText="Pulsa Escanear para leer el catálogo y ver sus MCPs."
          >
            {(entry) => {
              const endpoint = mcpCatalogEntryEndpoint(entry);
              return (
                <>
                  <span className="check-title">
                    {entry.name}
                    {catalog.installedIds.has(entry.id) && (
                      <span className="tool-chip on">instalado</span>
                    )}
                    <span className="tool-chip">{mcpCatalogAuthLabel(entry.auth)}</span>
                  </span>
                  <span className="check-sub">{entry.description || "Sin descripción."}</span>
                  {endpoint && (
                    <span className="check-sub">
                      <code>{endpoint}</code>
                    </span>
                  )}
                  {entry.categories.length > 0 && (
                    <span className="check-sub">{entry.categories.join(" · ")}</span>
                  )}
                  {entry.homepage && (
                    <span className="check-sub">
                      <ExternalLink
                        url={entry.homepage}
                        onClick={(event) => {
                          event.preventDefault();
                          event.stopPropagation();
                          openLink(entry.homepage!);
                        }}
                      >
                        {entry.homepage}
                      </ExternalLink>
                    </span>
                  )}
                </>
              );
            }}
          </CatalogEntryList>

          {tokenEntries.length > 0 && (
            <div className="settings-pane">
              {tokenEntries.map((entry) => {
                const auth = entry.auth;
                if (auth.type !== "token") return null;
                return (
                  <label key={entry.id} className="field">
                    <span>
                      Token de {entry.name} — <code>{auth.header}</code>
                      {auth.optional ? " (opcional)" : " (obligatorio)"}
                    </span>
                    <input
                      className="text-input"
                      type="password"
                      autoComplete="off"
                      value={tokens[entry.id] ?? ""}
                      aria-label={`Token de ${entry.name}`}
                      placeholder={auth.optional ? "Vacío = sin token" : "Token"}
                      onChange={(event) =>
                        setTokens((prev) => ({ ...prev, [entry.id]: event.target.value }))
                      }
                    />
                    {auth.helpUrl && (
                      <span className="muted small-text">
                        <ExternalLink
                          url={auth.helpUrl}
                          onClick={(event) => {
                            event.preventDefault();
                            openLink(auth.helpUrl!);
                          }}
                        >
                          Dónde conseguir el token
                        </ExternalLink>
                      </span>
                    )}
                  </label>
                );
              })}
            </div>
          )}

          <CatalogInstallRow
            busy={catalog.busy}
            count={catalog.chosen.length}
            label={(count) => `Instalar seleccionados (${count})`}
            onInstall={() => void catalog.installSelected()}
          >
            ~/.config/opencode
          </CatalogInstallRow>

          {catalog.installNotice && <div className="warning-box">{catalog.installNotice}</div>}

          <CatalogInstallResults results={catalog.results} label={mcpCatalogInstallLabel} />

          {catalog.restartNeeded && (
            <CatalogRestartBox
              message="Los MCPs ya están en la config global. El contexto del workspace se calculó con el catálogo anterior: hay que reiniciarlo para que opencode los cargue."
              busy={catalog.busy}
              canRestart={Boolean(onRestartWorkspace)}
              onRestart={() => void catalog.restartWorkspace()}
            />
          )}
        </>
      ) : (
        <p className="muted">Selecciona o añade una fuente para ver sus MCPs.</p>
      )}
    </CatalogSplitLayout>
  );
}
