/**
 * Editor de un perfil en modal con pestañas.
 *
 * La lista de Ajustes → Perfiles solo resume los perfiles; crear o editar abre
 * este diálogo. Base concentra identidad y checks, AGENTS.md muestra el texto
 * real global y el del repo asignado (más las capas propias del perfil), Modelos
 * el selector del chat, y Skills / Plugins / MCPs / Agentes lo que ve el perfil.
 */
import { useState } from "react";
import { Tabs } from "@base-ui/react/tabs";
import { useAppContext } from "../../context/AppContext";
import type { Library, ProfileManifest, Repo } from "../../../types";
import { Button } from "../ui";
import { Modal } from "../ui/Modal";
import { useProfileAgentsMd } from "../../hooks/useProfileAgentsMd";
import { useProfileModels } from "../../hooks/useProfileModels";
import { useProfileDraft } from "../../hooks/useProfileDraft";
import { ProfileBaseTab } from "./profile-editor/ProfileBaseTab";
import { ProfileAgentsMdTab } from "./profile-editor/ProfileAgentsMdTab";
import { ProfileModelsTab } from "./profile-editor/ProfileModelsTab";
import {
  ProfileAgentsTab,
  ProfileMcpsTab,
  ProfilePluginsTab,
  ProfileSkillsTab,
} from "./profile-editor/ProfileLibraryTabs";

type Props = {
  /** `null` crea un perfil nuevo; un manifiesto edita ese perfil. */
  profile: ProfileManifest | null;
  /** Perfiles existentes, para que el id derivado no choque. */
  profiles: ProfileManifest[];
  library: Library;
  /** Repos asignados a este perfil; de ahí sale el AGENTS.md del proyecto. */
  repos?: Repo[];
  onSaved: (profile: ProfileManifest) => void;
  onDeleted?: (id: string) => void;
  onLibraryChanged?: () => void | Promise<void>;
  onClose: () => void;
};

export function ProfileEditorDialog({
  profile,
  profiles,
  library,
  repos = [],
  onSaved,
  onDeleted,
  onLibraryChanged,
  onClose,
}: Props) {
  const composition = useAppContext();
  const profileId = profile?.id ?? null;
  const agents = useProfileAgentsMd({ composition, profileId, repos });
  const models = useProfileModels(composition);
  const draftState = useProfileDraft({
    composition,
    profile,
    profiles,
    agents,
    onSaved,
    onDeleted,
  });
  const [subscriptionFilter, setSubscriptionFilter] = useState("");
  const [tab, setTab] = useState("base");
  const { draft, busy, error } = draftState;

  return (
    <Modal
      title={profileId ? `Editar «${profile?.name}»` : "Nuevo perfil"}
      description="Los cambios se congelan por workspace; guardar incrementa la revisión del perfil."
      titleId="profile-editor-title"
      className="profile-editor-dialog"
      onClose={onClose}
      dismissible={!busy}
      closeDisabled={busy}
      footer={
        <>
          {profileId && (
            <Button
              className="danger-text"
              disabled={busy}
              onClick={() => void draftState.remove()}
            >
              Borrar perfil
            </Button>
          )}
          <span className="row">
            <Button onClick={onClose} disabled={busy}>
              Cancelar
            </Button>
            <Button
              variant="primary"
              disabled={busy || !agents.profileMdLoaded}
              onClick={() => void draftState.save()}
            >
              {busy ? "Guardando…" : "Guardar perfil"}
            </Button>
          </span>
        </>
      }
    >
      <Tabs.Root value={tab} onValueChange={(value) => setTab(String(value))}>
        <Tabs.List className="profile-tabs" aria-label="Secciones del perfil">
          <Tabs.Tab value="base">Base</Tabs.Tab>
          <Tabs.Tab value="agents-md">AGENTS.md</Tabs.Tab>
          <Tabs.Tab value="models">Modelos</Tabs.Tab>
          <Tabs.Tab value="skills">Skills</Tabs.Tab>
          <Tabs.Tab value="plugins">Plugins</Tabs.Tab>
          <Tabs.Tab value="mcps">MCPs</Tabs.Tab>
          <Tabs.Tab value="agents">Agentes</Tabs.Tab>
        </Tabs.List>

        <Tabs.Panel value="base" className="profile-tab-panel">
          <ProfileBaseTab
            draft={draft}
            setDraft={draftState.setDraft}
            codeMode={draftState.codeMode}
            onToggleCodeMode={draftState.toggleCodeMode}
          />
        </Tabs.Panel>

        <Tabs.Panel value="agents-md" className="profile-tab-panel">
          <ProfileAgentsMdTab agents={agents} />
        </Tabs.Panel>

        <Tabs.Panel value="models" className="profile-tab-panel">
          <ProfileModelsTab
            draft={draft}
            setDraft={draftState.setDraft}
            models={models}
            subscriptionFilter={subscriptionFilter}
            setSubscriptionFilter={setSubscriptionFilter}
            onRemoveModel={draftState.removeModel}
            onProviderDiscoveryChange={draftState.setProviderDiscovery}
          />
        </Tabs.Panel>

        <Tabs.Panel value="skills" className="profile-tab-panel">
          <ProfileSkillsTab
            draft={draft}
            setDraft={draftState.setDraft}
            library={library}
            onLibraryChanged={onLibraryChanged}
            onToggle={draftState.toggle}
          />
        </Tabs.Panel>

        <Tabs.Panel value="plugins" className="profile-tab-panel">
          <ProfilePluginsTab
            draft={draft}
            setDraft={draftState.setDraft}
            library={library}
            onToggle={draftState.toggle}
          />
        </Tabs.Panel>

        <Tabs.Panel value="mcps" className="profile-tab-panel">
          <ProfileMcpsTab
            draft={draft}
            setDraft={draftState.setDraft}
            library={library}
            onLibraryChanged={onLibraryChanged}
            onToggleMcp={draftState.toggleMcp}
            onToggleDirectMcp={draftState.toggleDirectMcp}
          />
        </Tabs.Panel>

        <Tabs.Panel value="agents" className="profile-tab-panel">
          <ProfileAgentsTab
            draft={draft}
            setDraft={draftState.setDraft}
            library={library}
            onToggle={draftState.toggle}
            onSetAgentFilter={draftState.setAgentFilter}
            onResetAgentFilter={draftState.resetAgentFilter}
          />
        </Tabs.Panel>
      </Tabs.Root>

      {(!agents.profileMdLoaded || !agents.filesLoaded) && (
        <p className="muted small-text">Cargando AGENTS.md…</p>
      )}
      {error && (
        <p className="inline-error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}
