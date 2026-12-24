/**
 * Ajustes → Biblioteca → Catálogo de skills.
 *
 * Lista las fuentes Git (tres por defecto y las añadidas), escanea una fuente
 * bajo demanda y permite instalar sus skills en la biblioteca global de
 * opencode. No ejecuta nada del repo: el trabajo de clonar y copiar vive en
 * Rust con sus propios límites.
 */
import { useCallback } from "react";
import { useAppContext } from "../../context/AppContext";
import { ExternalLink } from "../ExternalLink";
import { useCatalogSection } from "../../hooks/useCatalogSection";
import {
  catalogGithubUrl,
  catalogInstallLabel,
  installedCatalogSkillIds,
  searchCatalogSkills,
  type CatalogInstallResult,
  type CatalogSkill,
  type SkillCatalogDraft,
  type SkillCatalogSource,
} from "../../../domain/catalog/skillCatalog";
import {
  CatalogAddSourceForm,
  CatalogDetailHeader,
  CatalogEntryList,
  CatalogInstallResults,
  CatalogInstallRow,
  CatalogScanRow,
  CatalogSourcesSidebar,
  CatalogSplitLayout,
} from "./CatalogSectionParts";

const EMPTY_DRAFT: SkillCatalogDraft = { name: "", repo: "", subpath: "" };

type Props = {
  /** Recarga la biblioteca para que la skill aparezca sin reiniciar. */
  onLibraryChanged?: () => void | Promise<void>;
};

export function SkillCatalogSection({ onLibraryChanged }: Props) {
  const root = useAppContext();
  const loadSources = useCallback(() => root.skillCatalog.sources(), [root]);

  const catalog = useCatalogSection<
    SkillCatalogSource,
    CatalogSkill,
    SkillCatalogDraft,
    CatalogInstallResult
  >({
    loadSources,
    addSource: (sources, draft) => root.provideAddSkillCatalogSource().execute(sources, draft),
    removeSource: (sources, id) => root.provideRemoveSkillCatalogSource().execute(sources, id),
    restoreDefaults: () => root.provideRestoreDefaultSkillCatalogSources().execute(),
    scan: (source) => root.provideScanSkillCatalogSource().execute(source),
    findEntries: searchCatalogSkills,
    installedIds: installedCatalogSkillIds,
    isInstalled: (skill) => skill.installed,
    install: async ({ current, chosen, policy }) => ({
      results: await root.provideInstallCatalogSkills().execute(
        current,
        chosen.map((skill) => skill.subpath),
        policy,
      ),
    }),
    confirm: root.confirm,
    emptyDraft: EMPTY_DRAFT,
    onInstalled: onLibraryChanged,
    messages: {
      addNotice: (name) => `Fuente «${name}» añadida. Pulsa Escanear para ver sus skills.`,
      removeQuestion: (source) =>
        `¿Quitar la fuente «${source.name}» del catálogo? Las skills ya instaladas no se tocan.`,
      restoreQuestion:
        "¿Restaurar las fuentes por defecto? Se quitarán las fuentes añadidas, pero ninguna skill instalada se borra.",
      restoreNotice: "Catálogo restaurado a las fuentes por defecto.",
      scanEmptyNotice: "No se encontró ningún SKILL.md en esa fuente.",
      scanCountNotice: (found) =>
        `${found} skill${found === 1 ? "" : "s"} encontrada${found === 1 ? "" : "s"}.`,
      overwriteQuestion: (count) =>
        `${count} skill${count === 1 ? "" : "s"} ya están en ~/.config/opencode/skills. ¿Sobrescribirlas? Si cancelas, se omiten y solo se instalan las nuevas.`,
      overwriteTitle: "Skills ya instaladas",
      restartNotice: "",
    },
  });

  const githubUrl = catalog.current
    ? catalogGithubUrl(catalog.current.repo, catalog.current.subpath)
    : null;
  const sourceLabel = (source: SkillCatalogSource) =>
    source.subpath ? `${source.repo} · ${source.subpath}` : source.repo;

  return (
    <CatalogSplitLayout
      sidebar={
        <CatalogSourcesSidebar
          title="Catálogo de skills"
          addLabel="Añadir repositorio…"
          sources={catalog.sources}
          current={catalog.current}
          sourceLabel={sourceLabel}
          emptyText="No hay fuentes. Añade un repositorio Git con skills o restaura las de por defecto."
          busy={catalog.busy}
          onAdd={catalog.openAdd}
          onRestore={() => void catalog.restoreDefaults()}
          onSelect={catalog.selectSource}
        />
      }
    >
      {catalog.showAdd ? (
        <CatalogAddSourceForm
          heading="Añadir repositorio"
          badge="fuente Git"
          description={
            <>
              Se clona en superficial y se buscan carpetas con <code>SKILL.md</code>. El repo solo
              se lee; nunca se ejecuta su contenido.
            </>
          }
          busy={catalog.busy}
          error={catalog.error}
          onSubmit={(event) => void catalog.addSource(event)}
          onCancel={catalog.cancelAdd}
        >
          <label className="field">
            <span>Repositorio</span>
            <input
              className="text-input"
              value={catalog.draft.repo}
              placeholder="owner/repo o https://github.com/owner/repo"
              aria-label="Repositorio del catálogo"
              onChange={(event) => catalog.updateDraft({ repo: event.target.value })}
            />
          </label>
          <label className="field">
            <span>Nombre (opcional)</span>
            <input
              className="text-input"
              value={catalog.draft.name}
              placeholder="Si se deja vacío, se usa el nombre del repo"
              aria-label="Nombre de la fuente"
              onChange={(event) => catalog.updateDraft({ name: event.target.value })}
            />
          </label>
          <label className="field">
            <span>Subcarpeta (opcional)</span>
            <input
              className="text-input"
              value={catalog.draft.subpath}
              placeholder="p. ej. skills"
              aria-label="Subcarpeta de la fuente"
              onChange={(event) => catalog.updateDraft({ subpath: event.target.value })}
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
            <span>Repositorio</span>
            <strong>{catalog.current.repo}</strong>
            <span>Subcarpeta</span>
            <strong>{catalog.current.subpath ?? "raíz"}</strong>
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

          <CatalogScanRow
            busy={catalog.busy}
            hasEntries={catalog.entries.length > 0}
            onScan={() => void catalog.scan(catalog.current!)}
            query={catalog.query}
            onQueryChange={catalog.setQuery}
            placeholder="Buscar skill"
            searchLabel="Buscar skill en el catálogo"
          />

          {catalog.error && <div className="inline-error">{catalog.error}</div>}
          {catalog.notice && <p className="muted small-text">{catalog.notice}</p>}

          <CatalogEntryList
            entries={catalog.entries}
            visibleEntries={catalog.visibleEntries}
            selected={catalog.selected}
            onToggle={catalog.toggleEntry}
            emptySearchText="Ninguna skill coincide con la búsqueda."
            emptyInitialText="Pulsa Escanear para clonar el repo y buscar sus skills."
          >
            {(skill) => (
              <>
                <span className="check-title">
                  {skill.name}
                  {catalog.installedIds.has(skill.id) && (
                    <span className="tool-chip on">instalada</span>
                  )}
                </span>
                <span className="check-sub">{skill.description || "Sin descripción."}</span>
                <span className="check-sub">{skill.subpath}</span>
              </>
            )}
          </CatalogEntryList>

          <CatalogInstallRow
            busy={catalog.busy}
            count={catalog.chosen.length}
            label={(count) => `Instalar seleccionadas (${count})`}
            onInstall={() => void catalog.installSelected()}
          >
            ~/.config/opencode/skills
          </CatalogInstallRow>

          <CatalogInstallResults results={catalog.results} label={catalogInstallLabel} />
        </>
      ) : (
        <p className="muted">Selecciona o añade una fuente para ver sus skills.</p>
      )}
    </CatalogSplitLayout>
  );
}
