import { spawn, spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { createServer } from "node:net";
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const runtime = mkdtempSync(path.join(tmpdir(), "openconf-ui-native-"));
const app = path.join(root, "src-tauri/target/debug/opentemplates");
const webdriverPort = 4444;
const elementKey = "element-6066-11e4-a52e-4f735466cecf";
const keyCodes = {
  Enter: "\uE007",
  Tab: "\uE004",
  Escape: "\uE00C",
  Backspace: "\uE003",
  Delete: "\uE017",
  ArrowUp: "\uE013",
  ArrowDown: "\uE015",
  ArrowLeft: "\uE012",
  ArrowRight: "\uE014",
  Home: "\uE011",
  End: "\uE010",
  PageUp: "\uE00E",
  PageDown: "\uE00F",
  Space: "\uE00D",
  Control: "\uE009",
  Alt: "\uE00A",
  Shift: "\uE008",
  Meta: "\uE03D",
};

function findExecutable(candidates) {
  return candidates.find((candidate) => candidate && existsSync(candidate));
}

const tauriDriver =
  process.env.TAURI_DRIVER ??
  findExecutable([
    path.join(process.env.HOME ?? "", ".cargo/bin/tauri-driver"),
    "/tmp/opencode/tauri-driver/bin/tauri-driver",
  ]);
const webkitDriver =
  process.env.WEBKIT_WEBDRIVER ??
  findExecutable([
    "/usr/bin/WebKitWebDriver",
    "/tmp/opencode/webkit-driver/usr/bin/WebKitWebDriver",
  ]);

if (!tauriDriver || !webkitDriver) {
  console.error(
    "Faltan los drivers nativos. Consulta la instalación en docs/pruebas-manuales-ui.md.",
  );
  process.exit(1);
}

function ensureFreePort(port) {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", () => reject(new Error(`El puerto ${port} ya está ocupado.`)));
    server.listen(port, "127.0.0.1", () => server.close(resolve));
  });
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(url, isReady, child, description, timeoutMs = 30000) {
  const until = Date.now() + timeoutMs;
  while (Date.now() < until) {
    if (child.exitCode !== null) {
      throw new Error(`${description} terminó con código ${child.exitCode}.`);
    }
    try {
      const response = await fetch(url);
      const contentType = response.headers.get("content-type") ?? "";
      const body = contentType.includes("json") ? await response.json() : await response.text();
      if (response.ok && isReady(body)) return;
    } catch {
      // El proceso todavía está iniciando.
    }
    await delay(200);
  }
  throw new Error(`Tiempo agotado al esperar ${description}.`);
}

const safePath = "/usr/local/bin:/usr/bin:/bin";
let sessionId = null;
let closing = false;
let refs = new Map();
let readline;
let vite;
let driver;
let viteLog;
let driverLog;

async function request(method, endpoint, body) {
  const response = await fetch(`http://127.0.0.1:${webdriverPort}${endpoint}`, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = await response.json().catch(() => ({}));
  const value = payload.value;
  if (!response.ok || value?.error) {
    throw new Error(value?.message || `WebDriver ${response.status}: ${JSON.stringify(payload)}`);
  }
  return value;
}

async function execute(script) {
  return request("POST", `/session/${sessionId}/execute/sync`, { script, args: [] });
}

function remoteId(element) {
  return element?.[elementKey] ?? element?.ELEMENT;
}

async function getSnapshot() {
  const data = await execute(`
    const visible = (element) => {
      const rect = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return rect.width > 2 && rect.height > 2 && style.display !== "none" && style.visibility !== "hidden";
    };
    const elements = [...document.querySelectorAll(
      "button,a,input,select,textarea,summary,[role=button],[role=radio],[role=checkbox],[role=tab]"
    )].filter(visible).map((element, index) => {
      const type = element.getAttribute("type") || "";
      const label = (
        element.getAttribute("aria-label") ||
        [...(element.labels || [])].map((item) => item.innerText).join(" ") ||
        element.innerText ||
        element.getAttribute("placeholder") ||
        element.getAttribute("title") ||
        element.getAttribute("name") ||
        ""
      ).trim();
      return {
        ref: "e" + (index + 1),
        tag: element.tagName.toLowerCase(),
        type,
        role: element.getAttribute("role") || "",
        label,
        placeholder: element.getAttribute("placeholder") || "",
        checked: element.checked ?? element.getAttribute("aria-checked") ?? null,
        element
      };
    });
    return { title: document.title, url: location.href, text: document.body.innerText, elements };
  `);

  refs = new Map(
    data.elements
      .map((item) => [item.ref, { ...item, id: remoteId(item.element) }])
      .filter(([, item]) => item.id),
  );
  return {
    ...data,
    elements: [...refs.values()].map(
      ({ ref, tag, type: inputType, role, label, placeholder, checked }) => ({
        ref,
        tag,
        type: inputType,
        role,
        label,
        placeholder,
        checked,
      }),
    ),
  };
}

function matchRef(token) {
  if (refs.has(token)) return refs.get(token);
  const normalized = token.trim().toLocaleLowerCase();
  const all = [...refs.values()];
  return (
    all.find((item) => item.label.toLocaleLowerCase() === normalized) ??
    all.find((item) => item.label.toLocaleLowerCase().includes(normalized))
  );
}

async function target(token) {
  const until = Date.now() + 5000;
  while (Date.now() < until) {
    let item = matchRef(token);
    if (item) return item;
    await getSnapshot();
    item = matchRef(token);
    if (item) return item;
    await delay(100);
  }
  throw new Error(`No encuentro "${token}". Ejecuta snapshot y usa una ref o etiqueta visible.`);
}

async function click(token) {
  const item = await target(token.replace(/^(["'])(.*)\1$/, "$2"));
  await request("POST", `/session/${sessionId}/element/${item.id}/click`, {});
  console.log(`Clic: ${item.ref} ${item.label}`);
  refs = new Map();
}

async function type(token, value) {
  const item = await target(token);
  await request("POST", `/session/${sessionId}/element/${item.id}/click`, {});
  await request("POST", `/session/${sessionId}/element/${item.id}/clear`, {});
  await request("POST", `/session/${sessionId}/element/${item.id}/value`, {
    text: value,
    value: [...value],
  });
  console.log(`Escrito en ${item.ref} ${item.label}: ${value}`);
  refs = new Map();
}

function encodeKeys(input) {
  return input
    .split("+")
    .map((part) => keyCodes[part] ?? part)
    .join("");
}

async function press(key, token) {
  let id;
  if (token) {
    id = (await target(token)).id;
  } else {
    id = remoteId(await execute("return document.activeElement"));
  }
  if (!id) throw new Error("No hay un control enfocado. Pasa una ref a `press`.");
  const value = encodeKeys(key);
  await request("POST", `/session/${sessionId}/element/${id}/value`, {
    text: value,
    value: [...value],
  });
  console.log(`Tecla: ${key}`);
  refs = new Map();
}

async function waitForText(value) {
  const duration = value.match(/^(\d+)(ms|s)?$/);
  if (duration) {
    await delay(Number(duration[1]) * (duration[2] === "s" ? 1000 : 1));
    console.log(`Espera: ${value}`);
    return;
  }
  const until = Date.now() + 15000;
  while (Date.now() < until) {
    const text = await execute("return document.body.innerText");
    if (text.includes(value)) {
      console.log(`Visible: ${value}`);
      return;
    }
    await delay(200);
  }
  throw new Error(`No apareció "${value}" en 15 segundos.`);
}

async function screenshot(filename) {
  const image = await request("GET", `/session/${sessionId}/screenshot`);
  const name = filename || `native-${new Date().toISOString().replaceAll(":", "-")}.png`;
  const destination = path.resolve(filename ? process.cwd() : path.join(runtime, "captures"), name);
  mkdirSync(path.dirname(destination), { recursive: true });
  writeFileSync(destination, Buffer.from(image, "base64"));
  console.log(`Captura: ${destination}`);
}

async function logs() {
  const entries = await execute("return window.openconfUiNativeLogs ?? []");
  console.log(
    entries.length
      ? JSON.stringify(entries, null, 2)
      : "Sin errores/avisos capturados desde que se abrió esta sesión.",
  );
}

async function cleanup() {
  if (closing) return;
  closing = true;
  if (sessionId) {
    try {
      await request("DELETE", `/session/${sessionId}`);
    } catch {
      // La aplicación puede haberse cerrado desde el escritorio.
    }
    sessionId = null;
  }
  const children = [driver, vite].filter(Boolean);
  for (const child of children) {
    if (child.exitCode === null) child.kill("SIGINT");
  }
  await Promise.race([
    Promise.all(
      children
        .filter((child) => child.exitCode === null)
        .map((child) => new Promise((resolve) => child.once("exit", resolve))),
    ),
    delay(2500),
  ]);
  for (const child of children) {
    if (child.exitCode === null) child.kill("SIGTERM");
  }
  if (viteLog !== undefined) closeSync(viteLog);
  if (driverLog !== undefined) closeSync(driverLog);
}

process.on("SIGINT", () => {
  void cleanup().finally(() => process.exit(130));
});
process.on("SIGTERM", () => {
  void cleanup().finally(() => process.exit(143));
});

async function command(line) {
  const [name, ...rest] = line.trim().split(/\s+/);
  if (!name) return;
  const args = line.trim().slice(name.length).trim();
  if (name === "help") {
    console.log(
      "snapshot | click <ref|texto> | type <ref> <texto> | press <tecla> [ref] | wait <texto|ms|s> | screenshot [ruta] | logs | quit",
    );
  } else if (name === "snapshot") {
    const data = await getSnapshot();
    console.log(`Página: ${data.title} — ${data.url}\n\n${data.text}`);
    console.log("\nElementos:");
    for (const item of data.elements) {
      const details = [item.type, item.role].filter(Boolean).join(", ");
      console.log(`${item.ref} [${item.tag}${details ? `; ${details}` : ""}] ${item.label}`);
    }
  } else if (name === "click") {
    await click(args);
  } else if (name === "type") {
    const match = args.match(/^(?:"([^"]+)"|'([^']+)'|(e\d+))\s+([\s\S]*)$/);
    if (!match) throw new Error("Uso: type <ref|etiqueta> <texto>");
    await type(match[1] ?? match[2] ?? match[3], match[4]);
  } else if (name === "press") {
    await press(rest[0], rest[1]);
  } else if (name === "wait") {
    await waitForText(args);
  } else if (name === "screenshot") {
    await screenshot(args || undefined);
  } else if (name === "logs") {
    await logs();
  } else if (name === "quit" || name === "exit") {
    readline.close();
  } else {
    throw new Error(`Comando desconocido: ${name}. Escribe help.`);
  }
}

try {
  await ensureFreePort(1420);
  await ensureFreePort(webdriverPort);
  mkdirSync(runtime, { recursive: true });
  for (const name of ["home", "config", "data", "cache", "state", "captures", "gh"]) {
    mkdirSync(path.join(runtime, name), { recursive: true });
  }
  const disabledOpenCode = path.join(runtime, "opencode-disabled");
  writeFileSync(disabledOpenCode, "#!/bin/sh\nexit 1\n", { mode: 0o700 });

  const build = spawnSync(
    "cargo",
    ["build", "--manifest-path", path.join(root, "src-tauri/Cargo.toml"), "--no-default-features"],
    { cwd: root, stdio: "inherit" },
  );
  if (build.status !== 0) throw new Error(`cargo build terminó con código ${build.status ?? "?"}.`);

  viteLog = openSync(path.join(runtime, "vite.log"), "a");
  driverLog = openSync(path.join(runtime, "tauri-driver.log"), "a");
  vite = spawn(
    process.execPath,
    [path.join(root, "node_modules/vite/bin/vite.js"), "--mode", "ui-native"],
    {
      cwd: root,
      stdio: ["ignore", viteLog, viteLog],
    },
  );
  const isolatedEnv = {
    ...process.env,
    HOME: path.join(runtime, "home"),
    XDG_CONFIG_HOME: path.join(runtime, "config"),
    XDG_DATA_HOME: path.join(runtime, "data"),
    XDG_CACHE_HOME: path.join(runtime, "cache"),
    XDG_STATE_HOME: path.join(runtime, "state"),
    GH_CONFIG_DIR: path.join(runtime, "gh"),
    GIT_CONFIG_GLOBAL: path.join(runtime, "gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
    OPENCODE_BIN: disabledOpenCode,
    PATH: safePath,
  };
  driver = spawn(
    tauriDriver,
    [
      "--native-driver",
      webkitDriver,
      "--port",
      String(webdriverPort),
      "--native-host",
      "127.0.0.1",
    ],
    { cwd: root, env: isolatedEnv, stdio: ["ignore", driverLog, driverLog] },
  );

  await waitFor("http://127.0.0.1:1420/", (body) => typeof body === "string", vite, "Vite");
  await waitFor(
    `http://127.0.0.1:${webdriverPort}/status`,
    (body) => body?.value?.ready,
    driver,
    "tauri-driver",
  );
  const created = await request("POST", "/session", {
    capabilities: {
      alwaysMatch: {
        browserName: "wry",
        "tauri:options": { application: app },
      },
    },
  });
  sessionId = created.sessionId;
  await waitForText("OpenTemplates");
  if (await execute('return "__TAURI_INTERNALS__" in window')) {
    console.log("Runtime IPC de Tauri disponible.");
  }
  console.log(`App Tauri conectada por WebDriver (${created.capabilities.browserVersion}).`);
  console.log(`Perfil aislado: ${runtime}`);
  console.log(`Logs del driver/Vite: ${runtime}/tauri-driver.log, ${runtime}/vite.log`);
  console.log("Escribe help para ver los comandos; quit o Ctrl+C cierra la sesión.");

  readline = createInterface({ input: process.stdin, output: process.stdout, prompt: "ui> " });
  readline.prompt();
  for await (const line of readline) {
    try {
      await command(line);
    } catch (error) {
      console.error(error instanceof Error ? error.message : String(error));
    }
    if (!closing && !readline.closed) readline.prompt();
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  await cleanup();
}
