/** Pestaña AGENTS.md: fichero global real, del repo asignado y capas del perfil. */
import type { ProfileAgentsMdState } from "../../../hooks/useProfileAgentsMd";

export function ProfileAgentsMdTab({ agents }: { agents: ProfileAgentsMdState }) {
  return (
    <>
      <p className="muted small-text">
        Se muestran los ficheros AGENTS.md reales, no solo las capas del perfil. Puedes
        reescribirlos o vaciarlos por completo.
      </p>

      <label className="field" htmlFor="machine-agents-md">
        <span>AGENTS.md global de la máquina</span>
        <textarea
          id="machine-agents-md"
          className="text-area"
          rows={12}
          value={agents.machineMd}
          disabled={!agents.machineLoaded}
          placeholder="Reglas globales de opencode para todos los perfiles y workspaces…"
          onChange={(event) => agents.changeMachineMd(event.target.value)}
        />
      </label>
      <p className="muted small-text">
        Es el mismo para todos los perfiles; al guardar aquí cambia el AGENTS.md global de la
        máquina. Los workspaces existentes lo aplican al actualizar su base.
      </p>

      <section>
        <div className="section-head">
          <h3>AGENTS.md del proyecto</h3>
        </div>
        {agents.assignedRepos.length === 0 ? (
          <p className="muted small-text">
            Este perfil no está asignado a ningún repo. Asígnalo en Ajustes → Repositorios para ver
            y editar aquí su AGENTS.md.
          </p>
        ) : (
          <>
            {agents.assignedRepos.length > 1 && (
              <label className="field" htmlFor="profile-agents-md-repo">
                <span>Proyecto</span>
                <select
                  id="profile-agents-md-repo"
                  className="text-input"
                  value={agents.selectedRepoId ?? ""}
                  onChange={(event) => agents.setRepoChoice(event.target.value)}
                >
                  {agents.assignedRepos.map((repo) => (
                    <option key={repo.id} value={repo.id}>
                      {repo.name}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <p className="muted small-text">
              {agents.assignedRepos.find((repo) => repo.id === agents.selectedRepoId)?.path}
            </p>
            <label className="field" htmlFor="repo-agents-md">
              <span>AGENTS.md del repo</span>
              <textarea
                id="repo-agents-md"
                className="text-area"
                rows={12}
                value={agents.repoMd}
                disabled={!agents.repoLoaded}
                placeholder="Instrucciones del repo asignado a este perfil…"
                onChange={(event) => agents.changeRepoMd(event.target.value)}
              />
            </label>
            <p className="muted small-text">
              Los workspaces existentes aplican el cambio al actualizar su base.
            </p>
          </>
        )}
      </section>

      <details className="profile-layer-editors">
        <summary>Capas propias del perfil</summary>
        <p className="muted small-text">
          Se suman a los AGENTS.md reales solo en los workspaces que usen este perfil. No modifican
          los ficheros del repo ni el global de la máquina.
        </p>
        <label className="field" htmlFor="profile-global-agents-md">
          <span>Capa global del perfil</span>
          <textarea
            id="profile-global-agents-md"
            className="text-area"
            rows={8}
            value={agents.profileGlobalMd}
            disabled={!agents.profileMdLoaded}
            placeholder="Reglas extra para los workspaces que usen este perfil…"
            onChange={(event) => agents.setProfileGlobalMd(event.target.value)}
          />
        </label>
        <label className="field" htmlFor="profile-agents-md">
          <span>Capa del repo del perfil</span>
          <textarea
            id="profile-agents-md"
            className="text-area"
            rows={8}
            value={agents.profileRepoMd}
            disabled={!agents.profileMdLoaded}
            placeholder="Instrucciones propias de la base de este perfil…"
            onChange={(event) => agents.setProfileRepoMd(event.target.value)}
          />
        </label>
      </details>
    </>
  );
}
