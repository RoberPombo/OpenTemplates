import { describe, expect, test } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FilesPanel } from "../FilesPanel";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { makeFakeClient, makeWorkspace } from "../../../tests/fakes";

const textContent = {
  kind: "text" as const,
  text: "hola desde README\n",
  bytes: 19,
  truncated: false,
};

function setup(overrides: Partial<Parameters<typeof makeFakeClient>[0]> = {}) {
  const { client } = makeFakeClient({
    fileEntries: {
      "": [
        { path: "README.md", type: "file" },
        { path: "src/", type: "directory" },
      ],
      "src/": [
        { path: "src/a.ts", type: "file" },
        { path: "src/z.ts", type: "file" },
      ],
    },
    fileContents: {
      "README.md": textContent,
      "src/a.ts": {
        kind: "text",
        text: "export const a = 1;\n",
        bytes: 19,
        truncated: false,
      },
      "bin.dat": { kind: "binary", text: "", bytes: 4, truncated: false },
    },
    ...overrides,
  });
  render(<FilesPanel client={client as unknown as ChatServer} workspace={makeWorkspace()} />);
  return { client };
}

describe("FilesPanel", () => {
  test("lista el árbol y abre un fichero con file.read", async () => {
    const user = userEvent.setup();
    const { client } = setup();
    expect(await screen.findByRole("button", { name: "Abrir README.md" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Expandir src" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Abrir README.md" }));
    await waitFor(() =>
      expect(client.file.read).toHaveBeenCalledWith(expect.objectContaining({ path: "README.md" })),
    );
    expect(await screen.findByText("hola desde README")).toBeInTheDocument();
    expect(screen.getByText(/texto · 19 B/)).toBeInTheDocument();
  });

  test("expande una carpeta con carga perezosa y ordena sus hijos", async () => {
    const user = userEvent.setup();
    const { client } = setup();
    await screen.findByRole("button", { name: "Expandir src" });
    await user.click(screen.getByRole("button", { name: "Expandir src" }));
    await waitFor(() =>
      expect(client.file.list).toHaveBeenCalledWith(expect.objectContaining({ path: "src/" })),
    );
    expect(await screen.findByRole("button", { name: "Abrir a.ts" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Abrir z.ts" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Contraer src" }));
    expect(screen.queryByRole("button", { name: "Abrir a.ts" })).not.toBeInTheDocument();
  });

  test("abre ficheros de una carpeta expandida", async () => {
    const user = userEvent.setup();
    setup();
    await user.click(await screen.findByRole("button", { name: "Expandir src" }));
    await user.click(await screen.findByRole("button", { name: "Abrir a.ts" }));
    expect(await screen.findByText("export const a = 1;")).toBeInTheDocument();
  });

  test("marca binarios, cortes por tamaño y errores", async () => {
    const user = userEvent.setup();
    const { client } = setup({
      fileEntries: {
        "": [
          { path: "bin.dat", type: "file" },
          { path: "grande.txt", type: "file" },
        ],
      },
      fileContents: {
        "bin.dat": { kind: "binary", text: "", bytes: 4, truncated: false },
        "grande.txt": {
          kind: "text",
          text: "recortado",
          bytes: 300_000,
          truncated: true,
        },
      },
    });
    await user.click(await screen.findByRole("button", { name: "Abrir bin.dat" }));
    expect(await screen.findByText(/Archivo binario/)).toBeInTheDocument();
    expect(client.file.read).toHaveBeenCalledWith(expect.objectContaining({ path: "bin.dat" }));

    await user.click(screen.getByRole("button", { name: "Abrir grande.txt" }));
    expect(await screen.findByText(/Vista parcial/)).toBeInTheDocument();
    expect(screen.getByText("recortado")).toBeInTheDocument();
  });

  test("busca ficheros con file.find y abre el resultado", async () => {
    const user = userEvent.setup();
    const { client } = setup({
      fileResults: [
        { path: "src/a.ts", type: "file" },
        { path: "docs/guia.md", type: "file" },
      ],
    });
    await screen.findByRole("button", { name: "Abrir README.md" });

    await user.type(screen.getByLabelText("Buscar ficheros"), "a");
    await user.click(screen.getByRole("button", { name: "Buscar" }));

    await waitFor(() =>
      expect(client.file.find).toHaveBeenCalledWith({
        location: { directory: "/tmp/demo" },
        query: "a",
        type: "file",
        limit: 50,
      }),
    );
    expect(await screen.findByRole("list", { name: "Resultados para a" })).toBeInTheDocument();
    expect(screen.getByText("a.ts")).toBeInTheDocument();
    expect(screen.getByText("src")).toBeInTheDocument();
    expect(screen.getByText("guia.md")).toBeInTheDocument();
    expect(screen.queryByRole("tree", { name: "Árbol de ficheros" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Abrir a.ts" }));
    await waitFor(() =>
      expect(client.file.read).toHaveBeenCalledWith(expect.objectContaining({ path: "src/a.ts" })),
    );
    expect(await screen.findByText("export const a = 1;")).toBeInTheDocument();
    expect(screen.getByRole("tree", { name: "Árbol de ficheros" })).toBeInTheDocument();
  });

  test("sin resultados lo indica y al vaciar la búsqueda vuelve el árbol", async () => {
    const user = userEvent.setup();
    setup({ fileResults: [] });
    await screen.findByRole("button", { name: "Abrir README.md" });

    const input = screen.getByLabelText("Buscar ficheros");
    await user.type(input, "zzz");
    await user.click(screen.getByRole("button", { name: "Buscar" }));
    expect(await screen.findByText("Sin resultados para «zzz».")).toBeInTheDocument();

    await user.clear(input);
    expect(screen.getByRole("tree", { name: "Árbol de ficheros" })).toBeInTheDocument();
  });

  test("muestra el error de file.find sin perder el árbol", async () => {
    const user = userEvent.setup();
    setup({ fileFindError: new Error("búsqueda caída") });
    await screen.findByRole("button", { name: "Abrir README.md" });

    await user.type(screen.getByLabelText("Buscar ficheros"), "x");
    await user.click(screen.getByRole("button", { name: "Buscar" }));
    expect(await screen.findByText(/búsqueda caída/)).toBeInTheDocument();
    expect(screen.getByRole("tree", { name: "Árbol de ficheros" })).toBeInTheDocument();
  });

  test("muestra el error al no poder leer el árbol", async () => {
    const { client } = makeFakeClient();
    client.file.list.mockRejectedValueOnce(new Error("carpeta no accesible"));
    render(<FilesPanel client={client as unknown as ChatServer} workspace={makeWorkspace()} />);
    expect(await screen.findByText(/carpeta no accesible/)).toBeInTheDocument();
  });
});
