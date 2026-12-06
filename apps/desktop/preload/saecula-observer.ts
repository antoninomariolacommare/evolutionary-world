import { contextBridge, ipcRenderer } from "electron";

contextBridge.exposeInMainWorld("saeculaObserver", {
  status: () => ipcRenderer.invoke("saecula:status"),
  runtime: () => ipcRenderer.invoke("saecula:runtime"),
  snapshot: () => ipcRenderer.invoke("saecula:snapshot"),
  individuals: (after: string) => ipcRenderer.invoke("saecula:individuals", after),
  pause: (paused: boolean) => ipcRenderer.invoke("saecula:pause", paused),
  speed: (mult: number) => ipcRenderer.invoke("saecula:speed", mult),
  suspend: () => ipcRenderer.invoke("saecula:suspend"),
});
