import { describe, expect, test } from "vitest";
import { sessionToMarkdown } from "../chat/markdownExport";
import {
  REDACTED_PATH,
  REDACTED_SECRET,
  sanitizeTransfer,
  type SessionTransfer,
} from "../chat/transfer";

function makeTransfer(overrides: Partial<SessionTransfer> = {}): SessionTransfer {
  return {
    info: { id: "ses_1", title: "Refactor de login" },
    messages: [
      { id: "msg_1", type: "user", text: "hola" },
      {
        id: "msg_2",
        type: "assistant",
        content: [
          { type: "reasoning", text: "lo pienso\nsegunda línea" },
          {
            type: "tool",
            name: "read",
            state: { status: "completed", input: { path: "src/a.ts" } },
          },
          { type: "text", text: "buenas" },
        ],
      },
    ],
    ...overrides,
  };
}

describe("exportación a Markdown", () => {
  test("pinta título, usuario y agente con texto, razonamiento y herramientas", () => {
    expect(sessionToMarkdown(makeTransfer())).toBe(
      [
        "# Refactor de login",
        "",
        "## Usuario",
        "",
        "hola",
        "",
        "## Agente",
        "",
        "### Razonamiento",
        "",
        "> lo pienso",
        "> segunda línea",
        "",
        "### Herramienta: `read` (completed)",
        "",
        "Detalle: `src/a.ts`",
        "",
        "buenas",
        "",
      ].join("\n"),
    );
  });

  test("colapsa el título, escapa backticks y lista adjuntos", () => {
    const markdown = sessionToMarkdown(
      makeTransfer({
        info: { id: "ses_1", title: "  Plan\ncon salto  " },
        messages: [
          {
            id: "msg_1",
            type: "user",
            text: "",
            files: [{ name: "notas`raras.md" }, { name: "foto.png" }],
          },
          {
            id: "msg_2",
            type: "assistant",
            content: [{ type: "tool", name: "a`b", state: { status: "error" } }],
          },
        ],
      }),
    );

    expect(markdown).toContain("# Plan con salto\n");
    expect(markdown).toContain("_Adjuntos: ``notas`raras.md``, `foto.png`_");
    expect(markdown).toContain("### Herramienta: ``a`b`` (error)");
  });

  test("sin título usa «Sesión» e ignora mensajes que no son de la conversación", () => {
    const markdown = sessionToMarkdown(
      makeTransfer({
        info: { id: "ses_1" },
        messages: [
          { id: "msg_0", type: "system", text: "instrucciones internas" },
          { id: "msg_1", type: "model-switched", model: { id: "m", providerID: "p" } },
          { id: "msg_2", type: "user", text: "único" },
        ],
      }),
    );

    expect(markdown).toBe("# Sesión\n\n## Usuario\n\núnico\n");
  });

  test("un texto saneado no filtra rutas ni credenciales al Markdown", () => {
    const markdown = sessionToMarkdown(
      sanitizeTransfer(
        makeTransfer({
          info: { id: "ses_1", title: "Privada", location: { directory: "/home/ana/repo" } },
          messages: [
            {
              id: "msg_1",
              type: "user",
              text: "Mira /home/ana/repo y usa sk-abcdefghijklmnopqr",
            },
          ],
        }),
      ),
    );

    expect(markdown).not.toContain("/home/ana");
    expect(markdown).not.toContain("sk-abcdefghijklmnopqr");
    expect(markdown).toContain(REDACTED_PATH);
    expect(markdown).toContain(REDACTED_SECRET);
  });
});
