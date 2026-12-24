import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { useChatGoal } from "../useChatGoal";
import { CompositionRoot } from "../../../CompositionRoot";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { prefKeys } from "../../../domain/repositories/Preferences";
import { createGoal, parseGoal, serializeGoal } from "../../../domain/chat/goals";
import { makeFakeClient, makeNotificationGateway, makeWorkspace } from "../../../tests/fakes";

function setup(
  clientOptions: Parameters<typeof makeFakeClient>[0] = {},
  prepare?: (root: CompositionRoot) => void,
  configureClient?: (client: ReturnType<typeof makeFakeClient>["client"]) => void,
) {
  const { client } = makeFakeClient(clientOptions);
  configureClient?.(client);
  const root = new CompositionRoot({ notifications: makeNotificationGateway() });
  prepare?.(root);
  const dispatch = vi.fn();
  const view = renderHook(
    ({ loadedSession }: { loadedSession: string | null }) =>
      useChatGoal({
        client: client as unknown as ChatServer,
        sessionId: "s1",
        workspace: makeWorkspace(),
        root,
        sessions: [],
        messages: [],
        sessionsRef: { current: [] },
        loadedSession,
        busy: false,
        permissionsCount: 0,
        formsCount: 0,
        dispatch,
      }),
    { initialProps: { loadedSession: null as string | null } },
  );
  return { client, root, dispatch, ...view };
}

function persistActiveGoal(root: CompositionRoot) {
  const goal = createGoal({ text: "deja los tests en verde", now: 1 });
  root.preferences.set(prefKeys.goal("w1", "s1"), serializeGoal(goal));
}

beforeEach(() => {
  localStorage.clear();
});

describe("useChatGoal", () => {
  test("reanuda un objetivo activo cuando la sesión ya está cargada", async () => {
    const { client, dispatch, result, rerender } = setup({}, persistActiveGoal);
    await waitFor(() => expect(result.current.goal?.status).toBe("active"));
    // El modelo de decisión llega del catálogo: la reanudación lo espera.
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    rerender({ loadedSession: "s1" });

    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    expect(client.session.prompt).toHaveBeenCalledWith({
      sessionID: "s1",
      text: expect.stringContaining("Continúa con el objetivo: «deja los tests en verde»"),
    });
    expect(dispatch).toHaveBeenCalledWith({ kind: "executionStarted" });
  });

  test("pausar persiste el objetivo y no reanuda la sesión", async () => {
    const { client, root, result } = setup({}, persistActiveGoal);
    await waitFor(() => expect(result.current.goal?.status).toBe("active"));

    act(() => result.current.pauseGoal());

    expect(result.current.goal?.status).toBe("paused");
    const stored = parseGoal(root.preferences.get(prefKeys.goal("w1", "s1")));
    expect(stored?.status).toBe("paused");
    expect(client.session.prompt).not.toHaveBeenCalled();
  });
});

describe("useChatGoal — acciones y evaluación de turnos", () => {
  test("guardar crea y edita el objetivo; pausar, reanudar y quitar persisten", async () => {
    const { result, root, client } = setup();
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    await act(async () => {
      await result.current.saveGoal({ text: "deja verde", maxTurns: 4, maxCost: 5 });
    });
    expect(result.current.goal).toMatchObject({
      text: "deja verde",
      maxTurns: 4,
      maxCost: 5,
      status: "active",
    });
    expect(parseGoal(root.preferences.get(prefKeys.goal("w1", "s1")))?.text).toBe("deja verde");

    await act(async () => {
      await result.current.saveGoal({ text: "otro texto", maxTurns: 2, maxCost: null });
    });
    expect(result.current.goal).toMatchObject({
      text: "otro texto",
      maxTurns: 2,
      maxCost: null,
    });

    act(() => result.current.pauseGoalIfActive());
    expect(result.current.goal?.status).toBe("paused");
    act(() => result.current.resumeGoal());
    expect(result.current.goal?.status).toBe("active");

    act(() => result.current.removeGoal());
    expect(result.current.goal).toBeNull();
    expect(root.preferences.get(prefKeys.goal("w1", "s1"))).toBeNull();

    // Sin objetivo las acciones son no-op seguras.
    act(() => {
      result.current.pauseGoal();
      result.current.pauseGoalIfActive();
      result.current.resumeGoal();
    });
    expect(result.current.goal).toBeNull();
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("al cerrar turno con decisión continue envía continuación y marca ejecución", async () => {
    const { result, client, dispatch } = setup({}, persistActiveGoal);
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    act(() => result.current.onTurnEnd(false));

    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    expect(client.generate.decisions).toHaveBeenCalledWith(
      expect.objectContaining({ model: { providerID: "opencode", id: "jev-1.13-free" } }),
    );
    expect(client.session.prompt).toHaveBeenCalledWith({
      sessionID: "s1",
      text: expect.stringContaining("Continúa con el objetivo: «deja los tests en verde»"),
    });
    expect(dispatch).toHaveBeenCalledWith({ kind: "executionStarted" });
    expect(result.current.goal?.turns).toBe(1);
  });

  test("decisión done cierra el objetivo y notifica si la preferencia está activa", async () => {
    const { result, root, client } = setup(
      {
        decisionResults: [
          {
            verdict: "done",
            confidence: 1,
            cost: 0,
            tokens: { input: 1, output: 1 },
            error: null,
          },
        ],
      },
      persistActiveGoal,
    );
    root.preferences.set(prefKeys.notifications, "1");
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    act(() => result.current.onTurnEnd(false));

    await waitFor(() => expect(result.current.goal?.status).toBe("done"));
    expect(client.session.prompt).not.toHaveBeenCalled();
    expect(root.notifications.notify).toHaveBeenCalledWith(
      expect.objectContaining({ workspaceId: "w1", title: expect.stringContaining("Demo") }),
    );
    expect(parseGoal(root.preferences.get(prefKeys.goal("w1", "s1")))?.status).toBe("done");
  });

  test("turno fallido pausa sin evaluar ni notificar", async () => {
    const { result, client, root } = setup({}, persistActiveGoal);
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    act(() => result.current.onTurnEnd(true));

    await waitFor(() => expect(result.current.goal?.status).toBe("paused"));
    expect(client.generate.decisions).not.toHaveBeenCalled();
    expect(root.notifications.notify).not.toHaveBeenCalled();
  });

  test("permisos pendientes esperan sin evaluar la decisión", async () => {
    const { result, client } = setup(
      { permissions: [{ id: "p1", sessionID: "s1", action: "bash", resources: [] }] },
      persistActiveGoal,
    );
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    act(() => result.current.onTurnEnd(false));

    await waitFor(() => expect(client.permission.list).toHaveBeenCalled());
    await waitFor(() => expect(result.current.goal?.status).toBe("active"));
    expect(client.generate.decisions).not.toHaveBeenCalled();
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("si el evaluador falla pausa y expone el error", async () => {
    const { result, client } = setup(
      { decisionError: new Error("modelo caído") },
      persistActiveGoal,
    );
    await waitFor(() => expect(result.current.decisionModel).not.toBeNull());

    act(() => result.current.onTurnEnd(false));

    await waitFor(() => expect(result.current.goal?.status).toBe("paused"));
    expect(result.current.goalError).toBe("modelo caído");
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("sin modelo de decisión la reanudación pausa y avisa", async () => {
    const { result, rerender, client } = setup({}, persistActiveGoal, (fakeClient) => {
      fakeClient.model.list.mockRejectedValue(new Error("catálogo caído"));
    });
    await waitFor(() => expect(result.current.goal?.status).toBe("active"));
    expect(result.current.decisionModel).toBeNull();

    rerender({ loadedSession: "s1" });

    await waitFor(() => expect(result.current.goal?.status).toBe("paused"));
    expect(result.current.goalError).toBe(
      "Este workspace no tiene un modelo de decisión disponible.",
    );
    expect(client.session.prompt).not.toHaveBeenCalled();
  });
});
