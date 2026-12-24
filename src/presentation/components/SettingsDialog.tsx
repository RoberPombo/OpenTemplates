import { useState } from "react";
import { useAppContext } from "../context/AppContext";
import { AppearanceSettings } from "./AppearanceSettings";
import { CommandsSettings } from "./CommandsSettings";
import { ShortcutsSettings } from "./ShortcutsSettings";
import { ReposSection, SystemSection } from "./SettingsLibrarySections";
import { ProfilesSection } from "./settings/ProfilesSection";
import { ContextsSection } from "./settings/ContextsSection";
import { McpsSection } from "./settings/McpsSection";
import { SkillsSection } from "./settings/SkillsSection";
import { SkillCatalogSection } from "./settings/SkillCatalogSection";
import { McpCatalogSection } from "./settings/McpCatalogSection";
import { PluginCatalogSection } from "./settings/PluginCatalogSection";
import {
  APPLY_SECTIONS,
  NAV_GROUPS,
  NavIcon,
  isWorkspaceSection,
  type SettingsSectionId,
} from "./settings/navigation";
import { useWorkspaceSettingsForm } from "../hooks/useWorkspaceSettingsForm";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { Shortcut, ShortcutOverrides } from "../../domain/palette/keybindings";
import { NOTIFICATIONS_ON, notificationsEnabled } from "../../domain/chat/notifications";
import type { Library, ProfileManifest, Repo, Subprofile, Workspace } from "../../types";
import type { ChatGateway as WorkspaceClient } from "../../domain/repositories/ChatGateway";
import { Button } from "./ui";
import { Modal } from "./ui/Modal";

export type { SettingsSectionId } from "./settings/navigation";

type Props = {
  workspace?: Workspace | null;
  client?: WorkspaceClient | null;
  onWorkspaceUpdated?: (workspace: Workspace, warnings: string[]) => void;
  repos: Repo[];
  profiles: ProfileManifest[];
  subprofiles?: Subprofile[];
  library: Library;
  workspaces: Workspace[];
  worktreesRoot: string;
  defaultProfileId?: string | null;
  onReposChanged: (repos: Repo[]) => void;
  onProfilesChanged: (profiles: ProfileManifest[]) => void;
  onSubprofilesChanged?: (subprofiles: Subprofile[]) => void;
  /** Recarga la biblioteca global, p. ej. tras instalar una skill del catálogo. */
  onLibraryChanged?: () => void | Promise<void>;
  /** Reinicia el workspace activo tras instalar MCPs; si falta, no hay reinicio. */
  onRestartWorkspace?: () => Promise<void> | void;
  onUpdateWorkspaceProfile?: (id: string) => Promise<unknown>;
  onWorktreesRootChanged: (root: string) => void;
  shortcutOverrides?: ShortcutOverrides;
  onAssignShortcut?: (id: string, shortcut: Shortcut, replacedId?: string) => void;
  onResetShortcut?: (id: string) => void;
  onResetAllShortcuts?: () => void;
  onOpenPalette?: () => void;
  onClose: () => void;
  initialSection?: SettingsSectionId;
};

const NOOP = () => {};

function SectionHead({
  title,
  meta,
  description,
}: {
  title: string;
  meta?: string;
  description?: string;
}) {
  return (
    <div className="settings-section-head">
      <div className="section-head">
        <h3>{title}</h3>
        {meta && <span className="muted">{meta}</span>}
      </div>
      {description && <p className="muted small-text">{description}</p>}
    </div>
  );
}

export function SettingsDialog({
  workspace,
  client,
  onWorkspaceUpdated,
  repos,
  profiles,
  subprofiles = [],
  library,
  workspaces,
  worktreesRoot,
  defaultProfileId,
  onReposChanged,
  onProfilesChanged,
  onSubprofilesChanged = NOOP,
  onLibraryChanged,
  onRestartWorkspace,
  onUpdateWorkspaceProfile,
  onWorktreesRootChanged,
  shortcutOverrides = {},
  onAssignShortcut = NOOP,
  onResetShortcut = NOOP,
  onResetAllShortcuts = NOOP,
  onOpenPalette,
  onClose,
  initialSection = "appearance",
}: Props) {
  const root = useAppContext();
  const [section, setSection] = useState<SettingsSectionId>(initialSection);
  const [navQuery, setNavQuery] = useState("");
  const [notifications, setNotifications] = useState(() =>
    notificationsEnabled(root.preferences.get(prefKeys.notifications)),
  );
  const [notificationError, setNotificationError] = useState<string | null>(null);
  const [libraryRevision, setLibraryRevision] = useState(0);

  const {
    mcps,
    skills,
    statuses,
    selectedMcps,
    selectedSkills,
    model,
    experimentalTodo,
    experimentalFullCodemode,
    experimentalSessionAsset,
    worktreeMd,
    savingWorktree,
    budgetText,
    budgetError,
    applying,
    reapplying,
    error,
    warnings,
    applied,
    changeModel,
    changeExperimentalTodo,
    changeExperimentalFullCodemode,
    changeExperimentalSessionAsset,
    changeWorktreeMd,
    saveWorktreeMd,
    changeBudget,
    toggleMcp,
    toggleSkill,
    clearFeedback,
    apply,
    reapply,
  } = useWorkspaceSettingsForm({ workspace, client, onWorkspaceUpdated, libraryRevision });

  // Sin workspace no hay secciones que dependan de él: la sección efectiva es
  // apariencia aunque la seleccionada siga apuntando a una sección de workspace.
  const activeSection = !workspace && isWorkspaceSection(section) ? "appearance" : section;

  async function libraryChanged() {
    setLibraryRevision((prev) => prev + 1);
    await onLibraryChanged?.();
  }

  async function toggleNotifications() {
    setNotificationError(null);
    if (notifications) {
      root.preferences.set(prefKeys.notifications, "0");
      setNotifications(false);
      return;
    }
    const permission = await root.notifications.requestPermission();
    if (permission === "denied") {
      setNotificationError(
        "El sistema denegó el permiso de notificaciones. Actívalo en los ajustes del sistema y vuelve a intentarlo.",
      );
      return;
    }
    root.preferences.set(prefKeys.notifications, NOTIFICATIONS_ON);
    setNotifications(true);
  }

  const query = navQuery.trim().toLowerCase();
  const groups = NAV_GROUPS.map((group) => ({
    ...group,
    items: group.items.filter(
      (item) => (!group.workspaceOnly || workspace) && item.label.toLowerCase().includes(query),
    ),
  })).filter((group) => group.items.length > 0);
  const canApply = Boolean(workspace) && APPLY_SECTIONS.has(activeSection);
  const showStatus = Boolean(workspace) && isWorkspaceSection(activeSection);

  return (
    <Modal
      title="Ajustes"
      description={
        workspace ? `${workspace.name} · ${workspace.projectPath}` : "Preferencias de la aplicación"
      }
      className="settings"
      bodyClassName="settings-body"
      onClose={onClose}
      footer={
        canApply ? (
          <>
            <span className="muted">
              {applied ? "Aplicado" : "Los cambios afectan solo a este workspace"}
            </span>
            <span className="row">
              <Button onClick={onClose}>Cancelar</Button>
              <Button variant="primary" onClick={() => void apply()} disabled={applying}>
                {applying ? "Aplicando…" : "Aplicar"}
              </Button>
            </span>
          </>
        ) : undefined
      }
    >
      <div className="settings-shell">
        <aside className="settings-nav" aria-label="Secciones de ajustes">
          <input
            className="text-input settings-nav-search"
            value={navQuery}
            placeholder="Buscar configuración"
            aria-label="Buscar configuración"
            onChange={(event) => setNavQuery(event.target.value)}
          />
          {groups.map((group) => (
            <div key={group.label} className="settings-nav-group">
              <span className="settings-nav-label">{group.label}</span>
              {group.items.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className={`settings-nav-item ${activeSection === item.id ? "active" : ""}`}
                  aria-current={activeSection === item.id ? "page" : undefined}
                  onClick={() => {
                    setSection(item.id);
                    clearFeedback();
                  }}
                >
                  <NavIcon name={item.icon} />
                  <span>{item.label}</span>
                </button>
              ))}
            </div>
          ))}
        </aside>

        <div className="settings-main">
          {!workspace && isWorkspaceSection(activeSection) ? (
            <div className="settings-pane">
              <SectionHead
                title="Sin workspace"
                description="Selecciona un workspace en la barra lateral para configurar su modelo, skills, MCPs y presupuesto."
              />
            </div>
          ) : activeSection === "appearance" ? (
            <div className="settings-pane">
              <AppearanceSettings />
            </div>
          ) : activeSection === "commands" ? (
            <div className="settings-pane">
              <CommandsSettings
                overrides={shortcutOverrides}
                onOpenShortcuts={() => setSection("shortcuts")}
                onOpenPalette={onOpenPalette}
              />
            </div>
          ) : activeSection === "shortcuts" ? (
            <div className="settings-pane">
              <ShortcutsSettings
                overrides={shortcutOverrides}
                onAssign={onAssignShortcut}
                onReset={onResetShortcut}
                onResetAll={onResetAllShortcuts}
              />
            </div>
          ) : activeSection === "notifications" ? (
            <div className="settings-pane">
              <SectionHead
                title="Notificaciones"
                meta={notifications ? "activadas" : "desactivadas"}
                description="Preferencia global. Solo avisa si la ventana no tiene el foco; pide permiso al sistema la primera vez."
              />
              <label className={`check ${notifications ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={notifications}
                  aria-label="Avisarme cuando el agente termine o espere algo"
                  onChange={() => void toggleNotifications()}
                />
                <span className="check-main">
                  <span className="check-title">
                    Avisarme cuando el agente termine o espere algo
                  </span>
                  <span className="check-sub">
                    Se aplica a todos los workspaces de esta instalación.
                  </span>
                </span>
              </label>
              {notificationError && <div className="inline-error">{notificationError}</div>}
            </div>
          ) : activeSection === "model" ? (
            <div className="settings-pane">
              <SectionHead
                title="Modelo"
                meta="opcional"
                description="Modelo por defecto de este workspace. Vacío = el de la configuración global."
              />
              <input
                className="text-input"
                value={model}
                placeholder="provider/modelo (vacío = el de la config global)"
                onChange={(event) => changeModel(event.target.value)}
              />
            </div>
          ) : activeSection === "skills" ? (
            <SkillsSection skills={skills} selected={selectedSkills} onToggle={toggleSkill} />
          ) : activeSection === "mcps" ? (
            <McpsSection
              mcps={mcps}
              selected={selectedMcps}
              statuses={statuses}
              onToggle={toggleMcp}
            />
          ) : activeSection === "budget" ? (
            <div className="settings-pane">
              <SectionHead
                title="Presupuesto"
                meta="mensual · opcional"
                description="El Inspector avisa cuando el coste del rango supera este importe. Se guarda al editarlo como preferencia de este workspace: vacío significa sin límite y no toca la configuración del servidor."
              />
              <input
                className="text-input"
                type="number"
                inputMode="decimal"
                min="0"
                step="0.01"
                aria-label="Presupuesto mensual en dólares"
                placeholder="p. ej. 20"
                value={budgetText}
                onChange={(event) => changeBudget(event.target.value)}
              />
              {budgetError && <div className="inline-error">{budgetError}</div>}
            </div>
          ) : activeSection === "experimental" ? (
            <div className="settings-pane">
              <SectionHead
                title="Experimental"
                meta={
                  experimentalTodo || experimentalFullCodemode || experimentalSessionAsset
                    ? "activado"
                    : "desactivado"
                }
                description="Funciones del servidor opencode que aún no son estables. Este ajuste solo afecta a este workspace."
              />
              <label className={`check ${experimentalTodo ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={experimentalTodo}
                  aria-label="Activar todos del agente (experimental)"
                  onChange={(event) => changeExperimentalTodo(event.target.checked)}
                />
                <span className="check-main">
                  <span className="check-title">Todos del agente</span>
                  <span className="check-sub">
                    Activa la herramienta experimental <code>todowrite</code> y el pill de progreso
                    del chat. Se aplica al reiniciar el workspace. El flag forma parte del contexto:
                    al activarlo se estrena contexto y las sesiones anteriores no aparecen en esta
                    vista hasta desactivarlo.
                  </span>
                </span>
              </label>
              <label className={`check ${experimentalFullCodemode ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={experimentalFullCodemode}
                  aria-label="Activar Code Mode completo (experimental)"
                  onChange={(event) => changeExperimentalFullCodemode(event.target.checked)}
                />
                <span className="check-main">
                  <span className="check-title">Code Mode completo</span>
                  <span className="check-sub">
                    Mete <code>read</code>, <code>edit</code>, <code>write</code>,{" "}
                    <code>patch</code>, <code>shell</code>, <code>webfetch</code> y{" "}
                    <code>websearch</code> en el catálogo de <code>execute</code>, para que un
                    script investigue y edite. Es work in progress de opencode y puede cambiar o
                    romper. Como el flag forma parte del contexto, al cambiarlo se estrena contexto
                    y las sesiones anteriores no aparecen en esta vista hasta desactivarlo.
                  </span>
                </span>
              </label>
              <label className={`check ${experimentalSessionAsset ? "on" : ""}`}>
                <input
                  type="checkbox"
                  checked={experimentalSessionAsset}
                  aria-label="Activar assets de sesión (experimental)"
                  onChange={(event) => changeExperimentalSessionAsset(event.target.checked)}
                />
                <span className="check-main">
                  <span className="check-title">Assets de sesión</span>
                  <span className="check-sub">
                    Activa el índice experimental <code>session_asset</code> y el panel «Media» del
                    inspector (imágenes, vídeo, audio y documentos por sesión). El flag forma parte
                    del contexto: al cambiarlo se estrena contexto y las sesiones anteriores no
                    aparecen en esta vista hasta desactivarlo.
                  </span>
                </span>
              </label>
            </div>
          ) : activeSection === "workspace-profile" ? (
            <div className="settings-pane">
              <SectionHead
                title="Perfil"
                meta={
                  workspace?.profileId
                    ? `${workspace.profileId} · v${workspace.profileVersion ?? "?"}`
                    : "sin perfil"
                }
                description="La selección está congelada por workspace. Reaplicar toma la versión actual del perfil; editar el perfil no cambia este workspace por sí solo."
              />
              {workspace?.profileId ? (
                <button className="ghost" onClick={() => void reapply()} disabled={reapplying}>
                  {reapplying ? "Actualizando…" : "Actualizar base del worktree"}
                </button>
              ) : (
                <p className="muted small-text">
                  Este workspace no tiene perfil. Puedes crearlos y editarlos en Biblioteca →
                  Perfiles.
                </p>
              )}
              <label className="field" htmlFor="worktree-md">
                <span>Instrucciones del worktree</span>
                <textarea
                  id="worktree-md"
                  className="text-area"
                  rows={6}
                  value={worktreeMd}
                  placeholder="Hechos y reglas de este worktree; se añaden al AGENTS.md combinado…"
                  onChange={(event) => changeWorktreeMd(event.target.value)}
                />
              </label>
              <button
                className="ghost"
                onClick={() => void saveWorktreeMd()}
                disabled={savingWorktree}
              >
                {savingWorktree ? "Guardando…" : "Guardar instrucciones"}
              </button>
              <p className="muted small-text">
                Cambian el contexto del worktree: al guardar se estrena contexto y hay que reiniciar
                el workspace para aplicarlas.
              </p>
            </div>
          ) : activeSection === "contexts" ? (
            <ContextsSection />
          ) : activeSection === "repos" ? (
            <ReposSection
              repos={repos}
              workspaces={workspaces}
              profiles={profiles}
              subprofiles={subprofiles}
              onReposChanged={onReposChanged}
              onSubprofilesChanged={onSubprofilesChanged}
            />
          ) : activeSection === "profiles" ? (
            <ProfilesSection
              profiles={profiles}
              library={library}
              repos={repos}
              workspaces={workspaces}
              onProfilesChanged={onProfilesChanged}
              onUpdateWorkspaceProfile={onUpdateWorkspaceProfile}
              onLibraryChanged={libraryChanged}
            />
          ) : activeSection === "catalog" ? (
            <SkillCatalogSection onLibraryChanged={libraryChanged} />
          ) : activeSection === "mcp-catalog" ? (
            <McpCatalogSection
              onLibraryChanged={libraryChanged}
              onRestartWorkspace={onRestartWorkspace}
            />
          ) : activeSection === "plugin-catalog" ? (
            <PluginCatalogSection
              onLibraryChanged={libraryChanged}
              onRestartWorkspace={onRestartWorkspace}
            />
          ) : (
            <SystemSection
              worktreesRoot={worktreesRoot}
              defaultProfileId={defaultProfileId}
              onWorktreesRootChanged={onWorktreesRootChanged}
            />
          )}

          {showStatus && (warnings.length > 0 || error || applied) && (
            <div className="settings-status">
              {warnings.length > 0 && (
                <div className="warning-box">
                  {warnings.map((warning) => (
                    <p key={warning}>{warning}</p>
                  ))}
                </div>
              )}
              {error && <div className="inline-error">{error}</div>}
              {applied && !error && (
                <div className="ok-box">Cambios aplicados a este workspace.</div>
              )}
            </div>
          )}
        </div>
      </div>
    </Modal>
  );
}
