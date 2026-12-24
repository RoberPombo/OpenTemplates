/**
 * Árbol de ficheros del workspace con carga perezosa: cada carpeta se pide a
 * `file.list` al abrirla y cada fichero a `file.read` al pulsarlo. No hay
 * dependencia de resaltado: el visor es texto plano a propósito.
 */
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { errorText, formatBytes, toggleSetValue } from "../../domain/shared";
import {
  fileDirectory,
  fileDisplayName,
  sortFileEntries,
  type FileContent,
  type FileTreeEntry,
} from "../../domain/workspace/changes";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { Workspace } from "../../types";
import { Button, TextInput } from "./ui";
type Props = {
  client: ChatServer;
  workspace: Workspace;
};
const ROOT = "";
export function FilesPanel({ client, workspace }: Props) {
  const location = useMemo(() => ({ directory: workspace.projectPath }), [workspace.projectPath]);
  const [directories, setDirectories] = useState<Record<string, FileTreeEntry[]>>({});
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [loadingDir, setLoadingDir] = useState<string | null>(null);
  const [openFile, setOpenFile] = useState<string | null>(null);
  const [content, setContent] = useState<FileContent | null>(null);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [searched, setSearched] = useState<string | null>(null);
  const [found, setFound] = useState<FileTreeEntry[]>([]);
  const [searching, setSearching] = useState(false);
  useEffect(() => {
    let alive = true;
    // Se abre otro workspace: el árbol, la expansión y el fichero abierto son
    // del directorio anterior y deben descartarse antes de listar el nuevo.
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de directorio
    setDirectories({});
    setExpanded(new Set());
    setOpenFile(null);
    setContent(null);
    setError(null);
    setQuery("");
    setSearched(null);
    setFound([]);
    setSearching(false);
    client.file
      .list({ location })
      .then((result) => {
        if (alive) setDirectories({ [ROOT]: sortFileEntries(result.data) });
        return undefined;
      })
      .catch((err) => {
        if (alive) setError(errorText(err));
      });
    return () => {
      alive = false;
    };
  }, [client, location]);
  const loadDirectory = useCallback(
    async (path: string) => {
      setLoadingDir(path);
      setError(null);
      try {
        const result =
          path === ROOT
            ? await client.file.list({ location })
            : await client.file.list({ location, path });
        setDirectories((prev) => ({ ...prev, [path]: sortFileEntries(result.data) }));
      } catch (err) {
        setError(errorText(err));
      } finally {
        setLoadingDir(null);
      }
    },
    [client, location],
  );
  function toggleDirectory(path: string) {
    setExpanded((prev) => toggleSetValue(prev, path));
    if (!directories[path]) void loadDirectory(path);
  }
  async function readFile(path: string) {
    setOpenFile(path);
    setContent(null);
    setReading(true);
    setError(null);
    try {
      const result = await client.file.read({ location, path });
      setContent(result.data);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setReading(false);
    }
  }
  async function searchFiles() {
    const value = query.trim();
    if (!value) {
      setSearched(null);
      setFound([]);
      return;
    }
    setSearching(true);
    setError(null);
    try {
      const result = await client.file.find({
        location,
        query: value,
        type: "file",
        limit: 50,
      });
      setFound(sortFileEntries(result.data));
      setSearched(value);
    } catch (err) {
      setError(errorText(err));
      setSearched(null);
      setFound([]);
    } finally {
      setSearching(false);
    }
  }
  function renderEntries(parent: string, depth: number): ReactNode[] {
    const entries = directories[parent] ?? [];
    return entries.flatMap((entry) => {
      const name = fileDisplayName(entry.path);
      const isDirectory = entry.type === "directory";
      const isExpanded = expanded.has(entry.path);
      const row = (
        <button
          type="button"
          key={entry.path}
          className={`file-row ${openFile === entry.path ? "active" : ""}`}
          style={{ paddingLeft: `${8 + depth * 14}px` }}
          title={entry.path}
          aria-label={
            isDirectory ? `${isExpanded ? "Contraer" : "Expandir"} ${name}` : `Abrir ${name}`
          }
          aria-expanded={isDirectory ? isExpanded : undefined}
          onClick={() => {
            if (isDirectory) toggleDirectory(entry.path);
            else void readFile(entry.path);
          }}
        >
          <span className="file-kind" aria-hidden="true">
            {isDirectory ? (isExpanded ? "▾" : "▸") : "·"}
          </span>
          <span className="file-name">{name}</span>
        </button>
      );
      if (!isDirectory) return [row];
      const children: ReactNode[] = isExpanded ? renderEntries(entry.path, depth + 1) : [];
      const spinner =
        loadingDir === entry.path ? (
          <div
            className="file-row file-loading"
            style={{ paddingLeft: `${8 + (depth + 1) * 14}px` }}
            key={`${entry.path}:loading`}
          >
            Cargando…
          </div>
        ) : null;
      return spinner ? [row, spinner, ...children] : [row, ...children];
    });
  }
  return (
    <div className="files-panel">
      <div className="changes-toolbar">
        <span className="inspector-muted" title={workspace.projectPath}>
          {workspace.projectPath}
        </span>
        <button
          type="button"
          className="icon-button"
          title="Recargar árbol"
          aria-label="Recargar árbol"
          onClick={() => {
            setDirectories({});
            setExpanded(new Set());
            setOpenFile(null);
            setContent(null);
            void loadDirectory(ROOT);
          }}
        >
          ↻
        </button>
      </div>
      <form
        className="file-search"
        onSubmit={(event) => {
          event.preventDefault();
          void searchFiles();
        }}
      >
        <TextInput
          value={query}
          aria-label="Buscar ficheros"
          placeholder="Buscar ficheros…"
          onChange={(event) => {
            const value = event.target.value;
            setQuery(value);
            if (!value.trim()) {
              setSearched(null);
              setFound([]);
            }
          }}
        />
        <Button type="submit" size="small" disabled={searching || !query.trim()}>
          {searching ? "Buscando…" : "Buscar"}
        </Button>
      </form>
      {error && <div className="inline-error small-text">{error}</div>}
      {searching ? (
        <p className="inspector-empty">Buscando…</p>
      ) : searched !== null ? (
        <ul className="file-search-results" aria-label={`Resultados para ${searched}`}>
          {found.length === 0 ? (
            <p className="inspector-empty">Sin resultados para «{searched}».</p>
          ) : (
            found.map((entry) => {
              const name = fileDisplayName(entry.path);
              const directory = fileDirectory(entry.path);
              return (
                <li key={entry.path}>
                  <button
                    type="button"
                    className="file-row"
                    title={entry.path}
                    aria-label={`Abrir ${name}`}
                    onClick={() => {
                      setQuery("");
                      setSearched(null);
                      setFound([]);
                      void readFile(entry.path);
                    }}
                  >
                    <span className="file-kind" aria-hidden="true">
                      ·
                    </span>
                    <span className="file-name">{name}</span>
                    {directory && <span className="file-dir">{directory}</span>}
                  </button>
                </li>
              );
            })
          )}
        </ul>
      ) : (
        <div className="file-tree" role="tree" aria-label="Árbol de ficheros">
          {directories[ROOT] ? (
            renderEntries(ROOT, 0)
          ) : (
            <p className="inspector-empty">Cargando árbol…</p>
          )}
          {directories[ROOT]?.length === 0 && (
            <p className="inspector-empty">La carpeta del workspace está vacía.</p>
          )}
        </div>
      )}
      {openFile && (
        <section className="file-view" aria-label={`Contenido de ${openFile}`}>
          <header>
            <span className="change-name" title={openFile}>
              {fileDisplayName(openFile)}
            </span>
            {content && (
              <span className="inspector-muted">
                {content.kind === "binary" ? "binario" : "texto"} · {formatBytes(content.bytes)}
              </span>
            )}
            <button
              type="button"
              className="icon-button"
              title="Cerrar fichero"
              aria-label="Cerrar fichero"
              onClick={() => {
                setOpenFile(null);
                setContent(null);
              }}
            >
              ×
            </button>
          </header>
          {reading && <p className="inspector-empty">Leyendo…</p>}
          {!reading && content?.kind === "binary" && (
            <p className="inspector-empty">
              Archivo binario ({formatBytes(content.bytes)}); no se muestra su contenido.
            </p>
          )}
          {!reading && content?.kind === "text" && (
            <>
              {content.truncated && (
                <p className="callout info small-text">
                  Vista parcial: el fichero sigue después de {formatBytes(content.bytes)}.
                </p>
              )}
              <pre className="file-content">{content.text}</pre>
            </>
          )}
        </section>
      )}
    </div>
  );
}
