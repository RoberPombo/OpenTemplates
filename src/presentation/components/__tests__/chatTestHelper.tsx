import { expect } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { Chat } from "../Chat";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { ModelPolicy } from "../../../types";
import { makeFakeClient, makeNotificationGateway, makeWorkspace } from "../../../tests/fakes";

// Caracterización del comportamiento interactivo de Chat con un cliente fake.

export const rawMessages = [
  { type: "user", id: "u1", text: "hola", time: { created: 1 } },
  {
    type: "assistant",
    id: "a1",
    content: [{ type: "text", text: "respuesta" }],
    time: { created: 2 },
  },
];

export function renderChat(
  options: Parameters<typeof makeFakeClient>[0] = {},
  workspace = makeWorkspace(),
  props: {
    onWorkspaceActivity?: (workspaceId: string) => void;
    notifications?: ReturnType<typeof makeNotificationGateway>;
    openSessionId?: string | null;
    onSessionOpened?: () => void;
    modelPolicy?: ModelPolicy | null;
  } = {},
) {
  const { client, hub } = makeFakeClient(options);
  const notifications = props.notifications ?? makeNotificationGateway();
  const root = new CompositionRoot({
    notifications,
  });
  const view = render(
    <AppProvider root={root}>
      <Chat
        client={client as unknown as ChatServer}
        workspace={workspace}
        modelPolicy={props.modelPolicy}
        onWorkspaceActivity={props.onWorkspaceActivity}
        openSessionId={props.openSessionId}
        onSessionOpened={props.onSessionOpened}
      />
    </AppProvider>,
  );
  return { client, hub, view, notifications };
}

export async function ready(client: ReturnType<typeof makeFakeClient>["client"]) {
  await screen.findByPlaceholderText(/Planifica/);
  await waitFor(() => expect(client.session.create).toHaveBeenCalled());
}
