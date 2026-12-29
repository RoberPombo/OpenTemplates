/**
 * Prompt de handoff manual entre modelos/agentes: la sesión conserva su
 * historial y el destino recibe un traspaso explícito con el objetivo activo y
 * la nota libre del usuario. Dominio puro: solo construye texto.
 */
export type HandoffPromptInput = {
  targetModel: string;
  targetAgent: string;
  /** Objetivo de sesión vigente, si existe. */
  goal?: string | null;
  /** Nota libre del usuario; puede venir vacía. */
  note?: string | null;
};

export function buildHandoffPrompt({
  targetModel,
  targetAgent,
  goal,
  note,
}: HandoffPromptInput): string {
  const model = targetModel.trim();
  const agent = targetAgent.trim();
  const destination =
    [model ? `modelo «${model}»` : null, agent ? `agente «${agent}»` : null]
      .filter(Boolean)
      .join(" · ") || "nuevo responsable";
  const sections = [
    "# Handoff de sesión",
    `Destino: ${destination}.`,
    "Esta conversación se traspasa a un nuevo responsable. Continúa la tarea desde el estado actual: revisa el historial, los cambios ya realizados y las pruebas ejecutadas antes de actuar. No reinicies ni repitas trabajo ya completado.",
  ];
  const goalText = goal?.trim();
  if (goalText) sections.push(`## Objetivo de la sesión\n${goalText}`);
  const noteText = note?.trim();
  sections.push(
    noteText
      ? `## Nota de handoff\n${noteText}`
      : "## Nota de handoff\nSin nota adicional. Deduce los pendientes del historial y del estado actual del repositorio.",
  );
  return sections.join("\n\n");
}
