/**
 * Derivados de selección del chat: modelo activo, grupos por proveedor,
 * variante efectiva, skills habilitadas del workspace y etiquetas legibles.
 */
import { useCallback, useMemo } from "react";
import type { Workspace } from "../../types";
import type { ChatSkill } from "../../domain/chat/commands";
import { selectWorkspaceSkills } from "../../domain/chat/commands";
import {
  agentLabel,
  effectiveVariant as supportedVariant,
  groupModelsByProvider,
  modelLabel,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";

type Input = {
  models: ModelOption[];
  agents: AgentOption[];
  skillCatalog: ChatSkill[];
  workspace: Workspace;
  modelChoice: string;
  variant: string;
};

export function useChatSelection({
  models,
  agents,
  skillCatalog,
  workspace,
  modelChoice,
  variant,
}: Input) {
  const selectedModel = useMemo(
    () => models.find((model) => model.key === modelChoice) ?? null,
    [models, modelChoice],
  );
  const modelGroups = useMemo(() => groupModelsByProvider(models), [models]);
  const effectiveVariant = supportedVariant(variant, selectedModel);
  const skills = useMemo(
    () => selectWorkspaceSkills(skillCatalog, workspace.skills, workspace.disabledSkills),
    [skillCatalog, workspace.skills, workspace.disabledSkills],
  );
  const modelName = useCallback(
    (model: { providerID: string; id: string } | undefined) => modelLabel(models, model),
    [models],
  );
  const agentName = useCallback((id: string | undefined) => agentLabel(agents, id), [agents]);

  return {
    selectedModel,
    modelGroups,
    effectiveVariant,
    skills,
    modelName,
    agentName,
  };
}
