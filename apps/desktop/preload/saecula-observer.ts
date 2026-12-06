import { contextBridge, ipcRenderer } from "electron";

contextBridge.exposeInMainWorld("saeculaObserver", {
  status: () => ipcRenderer.invoke("saecula:status"),
  runtime: () => ipcRenderer.invoke("saecula:runtime"),
  snapshot: () => ipcRenderer.invoke("saecula:snapshot"),
  individuals: (after: string) => ipcRenderer.invoke("saecula:individuals", after),
  person: (id: string) => ipcRenderer.invoke("saecula:person", id),
  children: (id: string, after: string) => ipcRenderer.invoke("saecula:children", { id, after }),
  events: (id: string, domain: "vital" | "social", after?: [number, number]) =>
    ipcRenderer.invoke("saecula:events", { id, domain, after }),
  pause: (paused: boolean) => ipcRenderer.invoke("saecula:pause", paused),
  speed: (mult: number) => ipcRenderer.invoke("saecula:speed", mult),
  suspend: () => ipcRenderer.invoke("saecula:suspend"),
});
