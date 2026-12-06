import { app, BrowserWindow, dialog, ipcMain, Menu } from "electron";
import { mkdirSync } from "node:fs";
import * as path from "node:path";
import { isRendererNavigation } from "./navigation-guard";
import { installRendererCsp } from "./renderer-csp";

const renderer = path.join(__dirname, "..", "renderer", "index.html");
const port = Number(process.env.SAECULA_ARCHIVE_PORT);
const token = process.env.SAECULA_ARCHIVE_TOKEN ?? "";
delete process.env.SAECULA_ARCHIVE_TOKEN;

async function openObserver(): Promise<void> {
  if (!Number.isInteger(port) || port < 1 || port > 65535 || !/^[a-f0-9]{64}$/i.test(token)) {
    throw new Error("Set SAECULA_ARCHIVE_PORT and SAECULA_ARCHIVE_TOKEN for the running archive.");
  }
  const base = `http://127.0.0.1:${port}/saecula/v1`;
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
  win.webContents.on("will-frame-navigate", (event) => {
    if (!isRendererNavigation(event.url, renderer)) event.preventDefault();
  });
  win.webContents.on("will-redirect", (event) => event.preventDefault());

  async function request(route: string, method = "GET", body?: object): Promise<Response> {
    const response = await fetch(`${base}/${route}`, {
      method,
      headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
      body: body && JSON.stringify(body),
      redirect: "error",
      signal: AbortSignal.timeout(8000),
    });
    if (!response.ok) throw new Error(`Archive request failed (${response.status}).`);
    return response;
  }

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

  handle("status", async () => (await request("status")).json());
  handle("runtime", async () => (await request("runtime")).json());
  handle("snapshot", async () => (await request("snapshot")).arrayBuffer());
  handle("individuals", async (after) => {
    if (typeof after !== "string" || Buffer.byteLength(after) > 256) throw new Error("Invalid census cursor.");
    const query = new URLSearchParams({ after, limit: "25" });
    return (await request(`individuals?${query}`)).json();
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

  await win.loadFile(renderer);
  win.show();
}

app.setName("Saecula");
const data = path.join(app.getPath("appData"), "Saecula");
mkdirSync(data, { recursive: true });
app.setPath("userData", data);
if (process.platform === "win32") app.setAppUserModelId("org.saecula.observer");
app.on("window-all-closed", () => app.quit());
void app.whenReady().then(openObserver).catch((error: unknown) => {
  dialog.showErrorBox("Saecula", error instanceof Error ? error.message : "Unable to open the observer.");
  app.exit(1);
});
