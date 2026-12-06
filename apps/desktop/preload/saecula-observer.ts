import { contextBridge, ipcRenderer } from "electron";

contextBridge.exposeInMainWorld("saeculaObserver", {
  catalogMode: () => ipcRenderer.invoke("saecula:catalog-mode"),
  listWorlds: () => ipcRenderer.invoke("saecula:catalog-list"),
  importWorld: () => ipcRenderer.invoke("saecula:catalog-import"),
  createWorld: (name: string, seed: string) => ipcRenderer.invoke("saecula:catalog-create", { name, seed }),
  openWorld: (id: string, resume: boolean) => ipcRenderer.invoke("saecula:catalog-open", { id, resume }),
  concludeWorld: (id: string) => ipcRenderer.invoke("saecula:catalog-conclude", id),
  closeWorld: () => ipcRenderer.invoke("saecula:catalog-back"),
  status: () => ipcRenderer.invoke("saecula:status"),
  runtime: () => ipcRenderer.invoke("saecula:runtime"),
  snapshot: () => ipcRenderer.invoke("saecula:snapshot"),
  individuals: (after: string) => ipcRenderer.invoke("saecula:individuals", after),
  communities: (after: string) => ipcRenderer.invoke("saecula:communities", after),
  communityEvents: (id: string, conflicts: boolean, after?: [number, number]) =>
    ipcRenderer.invoke("saecula:community-events", { id, conflicts, after }),
  person: (id: string) => ipcRenderer.invoke("saecula:person", id),
  livePerson: (id: string) => ipcRenderer.invoke("saecula:live-person", id),
  children: (id: string, after: string) => ipcRenderer.invoke("saecula:children", { id, after }),
  events: (id: string, domain: "vital" | "social", after?: [number, number]) =>
    ipcRenderer.invoke("saecula:events", { id, domain, after }),
  pause: (paused: boolean) => ipcRenderer.invoke("saecula:pause", paused),
  speed: (mult: number) => ipcRenderer.invoke("saecula:speed", mult),
  suspend: () => ipcRenderer.invoke("saecula:suspend"),
  stop: () => ipcRenderer.invoke("saecula:stop"),
});
