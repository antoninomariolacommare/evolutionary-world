import { app, BrowserWindow, dialog, ipcMain, Menu } from "electron";
import { mkdirSync } from "node:fs";
import * as path from "node:path";
import { isRendererNavigation } from "./navigation-guard";
import { installRendererCsp } from "./renderer-csp";
import { archiveRequest, WorldCatalog, type Connection } from "./saecula-catalog";

const renderer = path.join(__dirname, "..", "renderer", "index.html");
const port = Number(process.env.SAECULA_ARCHIVE_PORT);
const token = process.env.SAECULA_ARCHIVE_TOKEN ?? "";
delete process.env.SAECULA_ARCHIVE_TOKEN;

async function openObserver(): Promise<void> {
  const external = Number.isInteger(port) && port > 0 && port <= 65535 && /^[a-f0-9]{64}$/i.test(token);
  const binary = process.platform === "win32" ? "simulation-rs.exe" : "simulation-rs";
  const executable = app.isPackaged ? path.join(process.resourcesPath, "bin", binary) :
    path.resolve(__dirname, "../../../../target/release", binary);
  const catalog = new WorldCatalog(app.getPath("userData"), executable);
  let connection: Connection | undefined = external ? { port, token } : undefined;
  const win = new BrowserWindow({
    title: "Saecula",
    width: 1350,
    height: 850,
    minWidth: 850,
    minHeight: 600,
    backgroundColor: "#151815",
    show: false,
    webPreferences: {
      preload: path.join(__dirname, "..", "preload", "saecula-observer.js"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  Menu.setApplicationMenu(null);
  installRendererCsp(win.webContents.session, true);
  win.webContents.session.webRequest.onBeforeRequest(
    { urls: ["http://*/*", "https://*/*", "ws://*/*", "wss://*/*"] },
    (_details, callback) => callback({ cancel: true }),
  );
  win.webContents.session.setPermissionCheckHandler(() => false);
  win.webContents.session.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.on("page-title-updated", (event) => event.preventDefault());
  win.webContents.on("will-frame-navigate", (event) => {
    if (!isRendererNavigation(event.url, renderer)) event.preventDefault();
  });
  win.webContents.on("will-redirect", (event) => event.preventDefault());

  async function request(route: string, method = "GET", body?: object): Promise<Response> {
    if (!connection) throw new Error("Seleziona un mondo dal catalogo.");
    return archiveRequest(connection, route, method, body);
  }

  async function releaseObservation(): Promise<void> {
    const active = connection;
    connection = undefined;
    if (!active || external) return;
    try {
      const state = await (await archiveRequest(active, "runtime")).json() as { active: boolean };
      if (!state.active) await archiveRequest(active, "stop", "POST");
    } catch { /* The process may already have stopped. */ }
  }

  handle("catalog-mode", async () => !external);
  handle("catalog-list", () => catalog.list());
  handle("catalog-import", async () => {
    const selection = await dialog.showOpenDialog(win, { properties: ["openDirectory"] });
    if (!selection.canceled && selection.filePaths[0]) await catalog.importArchive(selection.filePaths[0]);
  });
  handle("catalog-create", async (value) => {
    await releaseObservation();
    const result = await catalog.create(value);
    connection = result.connection;
    return result.id;
  });
  handle("catalog-open", async (value) => {
    const { id, resume } = (value ?? {}) as { id?: unknown; resume?: unknown };
    if (typeof resume !== "boolean") throw new Error("Operazione non valida.");
    await releaseObservation();
    connection = await catalog.open(id, resume);
  });
  handle("catalog-conclude", (id) => catalog.conclude(id));
  handle("catalog-back", releaseObservation);
  win.on("closed", () => { void releaseObservation(); });

  function handle(channel: string, run: (value: unknown) => Promise<unknown>): void {
    ipcMain.handle(`saecula:${channel}`, (event, value: unknown) => {
      const frame = event.senderFrame;
      if (!frame || event.sender !== win.webContents || frame !== win.webContents.mainFrame ||
          !isRendererNavigation(frame.url, renderer)) {
        throw new Error("Archive IPC is restricted to the observer window.");
      }
      return run(value);
    });
  }

  function individualRoute(id: unknown): string {
    if (typeof id !== "string" || !id || id === "." || id === ".." || Buffer.byteLength(id) > 256) {
      throw new Error("Invalid individual ID.");
    }
    return `individuals/${encodeURIComponent(id)}`;
  }

  handle("status", async () => (await request("status")).json());
  handle("runtime", async () => (await request("runtime")).json());
  handle("snapshot", async () => (await request("snapshot")).arrayBuffer());
  handle("individuals", async (after) => {
    if (typeof after !== "string" || Buffer.byteLength(after) > 256) throw new Error("Invalid census cursor.");
    const query = new URLSearchParams({ after, limit: "25" });
    return (await request(`individuals?${query}`)).json();
  });
  handle("communities", async (after) => {
    if (typeof after !== "string" || Buffer.byteLength(after) > 256) throw new Error("Cursore non valido.");
    return (await request(`communities?${new URLSearchParams({ after, limit: "25" })}`)).json();
  });
  handle("community-events", async (value) => {
    const { id, conflicts, after } = (value ?? {}) as { id?: unknown; conflicts?: unknown; after?: unknown };
    if (typeof conflicts !== "boolean") throw new Error("Filtro non valido.");
    const query = new URLSearchParams({ conflicts: String(conflicts), limit: "25" });
    if (after !== undefined) {
      if (!Array.isArray(after) || after.length !== 2 || !after.every((part) => Number.isSafeInteger(part) && part >= 0)) throw new Error("Cursore non valido.");
      query.set("after_sequence", String(after[0]));
      query.set("after_ordinal", String(after[1]));
    }
    const route = individualRoute(id).replace(/^individuals/, "communities");
    return (await request(`${route}/events?${query}`)).json();
  });
  handle("person", async (id) => (await request(individualRoute(id))).json());
  handle("live-person", async (id) => (await request(`${individualRoute(id)}/live`)).json());
  handle("children", async (value) => {
    const { id, after } = value as { id?: unknown; after?: unknown } ?? {};
    if (typeof after !== "string" || Buffer.byteLength(after) > 256) throw new Error("Invalid child cursor.");
    const query = new URLSearchParams({ after, limit: "25" });
    return (await request(`${individualRoute(id)}/children?${query}`)).json();
  });
  handle("events", async (value) => {
    const { id, domain, after } = value as { id?: unknown; domain?: unknown; after?: [number, number] } ?? {};
    if (domain !== "vital" && domain !== "social") throw new Error("Invalid event domain.");
    const query = new URLSearchParams({ domain, limit: "25" });
    if (after !== undefined) {
      if (!Array.isArray(after) || after.length !== 2 || !after.every((part) => Number.isSafeInteger(part) && part >= 0)) {
        throw new Error("Invalid historical cursor.");
      }
      query.set("after_sequence", String(after[0]));
      query.set("after_ordinal", String(after[1]));
    }
    return (await request(`${individualRoute(id)}/events?${query}`)).json();
  });
  handle("pause", async (paused) => {
    if (typeof paused !== "boolean") throw new Error("Invalid pause state.");
    return (await request("runtime", "POST", { control: paused ? "pause" : "resume" })).json();
  });
  handle("speed", async (mult) => {
    if (typeof mult !== "number" || !Number.isFinite(mult) || mult < 0.25 || mult > 50) {
      throw new Error("Invalid simulation speed.");
    }
    return (await request("runtime", "POST", { control: "speed", mult })).json();
  });
  handle("suspend", async () => (await request("suspend", "POST")).json());
  handle("stop", async () => { await request("stop", "POST"); connection = undefined; });

  await win.loadFile(renderer);
  win.show();
}

app.setName("Saecula");
const data = app.commandLine.getSwitchValue("user-data-dir") || path.join(app.getPath("appData"), "Saecula");
mkdirSync(data, { recursive: true });
app.setPath("userData", data);
if (process.platform === "win32") app.setAppUserModelId("org.saecula.observer");
app.on("window-all-closed", () => app.quit());
if (!app.requestSingleInstanceLock()) app.quit();
else void app.whenReady().then(openObserver).catch((error: unknown) => {
  dialog.showErrorBox("Saecula", error instanceof Error ? error.message : "Unable to open the observer.");
  app.exit(1);
});
