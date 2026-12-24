/**
 * Carga y persistencia de los AGENTS.md que edita el perfil: capas propias
 * (repo/global), fichero global real de la máquina y fichero del repo asignado.
 */
import { useEffect, useMemo, useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { Repo } from "../../types";

type Options = {
  composition: CompositionRoot;
  profileId: string | null;
  repos: Repo[];
};

export function useProfileAgentsMd({ composition, profileId, repos }: Options) {
  const [profileRepoMd, setProfileRepoMd] = useState("");
  const [profileGlobalMd, setProfileGlobalMd] = useState("");
  const [profileMdLoaded, setProfileMdLoaded] = useState(profileId === null);
  const [machineMd, setMachineMd] = useState("");
  const [machineLoaded, setMachineLoaded] = useState(false);
  const [machineDirty, setMachineDirty] = useState(false);
  const [repoMd, setRepoMd] = useState("");
  const [repoLoaded, setRepoLoaded] = useState(true);
  const [repoDirty, setRepoDirty] = useState(false);
  const [repoChoice, setRepoChoice] = useState<string | null>(null);

  const assignedRepos = useMemo(
    () => (profileId ? repos.filter((repo) => repo.profileId === profileId) : []),
    [profileId, repos],
  );
  const selectedRepoId = assignedRepos.some((repo) => repo.id === repoChoice)
    ? repoChoice
    : (assignedRepos[0]?.id ?? null);
  const filesLoaded = machineLoaded && (!selectedRepoId || repoLoaded);

  useEffect(() => {
    // Un perfil nuevo ya arranca con AGENTS.md vacío y profileMdLoaded=true.
    if (!profileId) return;
    let alive = true;
    // oxlint-disable-next-line react/set-state-in-effect -- marca la carga del AGENTS.md del perfil
    setProfileMdLoaded(false);
    Promise.all([
      composition.profiles.agentsMd(profileId),
      composition.profiles.globalAgentsMd(profileId),
    ])
      .then(([repoText, globalText]) => {
        if (!alive) return undefined;
        setProfileRepoMd(repoText);
        setProfileGlobalMd(globalText);
        setProfileMdLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setProfileRepoMd("");
        setProfileGlobalMd("");
        setProfileMdLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition, profileId]);

  useEffect(() => {
    let alive = true;
    composition.profiles
      .machineAgentsMd()
      .then((text) => {
        if (!alive) return undefined;
        setMachineMd(text);
        setMachineLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setMachineMd("");
        setMachineLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition]);

  useEffect(() => {
    if (!selectedRepoId) {
      /* oxlint-disable-next-line react/set-state-in-effect -- sin repo asignado no hay fichero que cargar */
      setRepoLoaded(true);
      return;
    }
    let alive = true;
    /* oxlint-disable-next-line react/set-state-in-effect -- marca la carga del AGENTS.md del repo */
    setRepoLoaded(false);
    setRepoDirty(false);
    composition.profiles
      .repoAgentsMd(selectedRepoId)
      .then((text) => {
        if (!alive) return undefined;
        setRepoMd(text);
        setRepoLoaded(true);
        return undefined;
      })
      .catch(() => {
        if (!alive) return undefined;
        setRepoMd("");
        setRepoLoaded(true);
        return undefined;
      });
    return () => {
      alive = false;
    };
  }, [composition, selectedRepoId]);

  function changeMachineMd(value: string) {
    setMachineMd(value);
    setMachineDirty(true);
  }

  function changeRepoMd(value: string) {
    setRepoMd(value);
    setRepoDirty(true);
  }

  async function persist(targetProfileId: string) {
    await composition.profiles.saveAgentsMd(targetProfileId, profileRepoMd);
    await composition.profiles.saveGlobalAgentsMd(targetProfileId, profileGlobalMd);
    if (machineDirty) await composition.profiles.saveMachineAgentsMd(machineMd);
    if (selectedRepoId && repoDirty) {
      await composition.profiles.saveRepoAgentsMd(selectedRepoId, repoMd);
    }
  }

  return {
    profileRepoMd,
    setProfileRepoMd,
    profileGlobalMd,
    setProfileGlobalMd,
    profileMdLoaded,
    machineMd,
    machineLoaded,
    changeMachineMd,
    repoMd,
    repoLoaded,
    changeRepoMd,
    assignedRepos,
    selectedRepoId,
    setRepoChoice,
    filesLoaded,
    persist,
  };
}

export type ProfileAgentsMdState = ReturnType<typeof useProfileAgentsMd>;
