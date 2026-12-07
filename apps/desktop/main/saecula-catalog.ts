import { execFile, spawn } from "node:child_process";
import { createHash, randomBytes, randomUUID } from "node:crypto";
import { closeSync, openSync } from "node:fs";
import * as fs from "node:fs/promises";
import * as path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { promisify } from "node:util";

const execute = promisify(execFile);
const worldId = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/;
const digest = /^[a-f0-9]{64}$/;
const missing = (error: unknown) => (error as NodeJS.ErrnoException)?.code === "ENOENT";

export interface Connection { port: number; token: string }
interface ControlRecord { token: string; launch: string; mode: "create" | "resume" | "observe" }
interface Metadata { name: string; seed: string; executable: string; archivePath?: string; worldId?: string }
interface WorldStatus {
  state: "ACTIVE" | "SUSPENDED" | "CONCLUDED";
  engine_matches: boolean;
  engine_id: string;
  durable_tick: number;
  world_id: string;
  seed?: string | null;
}
export interface CatalogWorld extends Omit<Metadata, "archivePath" | "worldId"> {
  id: string;
  status?: WorldStatus;
  reachable: boolean;
  problem?: string;
}

export async function archiveRequest(connection: Connection, route: string, method = "GET", body?: object): Promise<Response> {
  const response = await fetch(`http://127.0.0.1:${connection.port}/saecula/v1/${route}`, {
    method,
    headers: { Authorization: `Bearer ${connection.token}`, "Content-Type": "application/json" },
    body: body && JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(method === "GET" ? 4000 : 30000),
  });
  if (!response.ok) throw new Error(`L’archivio ha rifiutato l’operazione (${response.status}). Controlla lo stato del mondo.`);
  return response;
}

async function writeRecord(file: string, value: object): Promise<void> {
  const tmp = `${file}.${randomUUID()}.tmp`;
  const handle = await fs.open(tmp, "wx", 0o600);
  try { await handle.writeFile(JSON.stringify(value)); await handle.sync(); } finally { await handle.close(); }
  await fs.rename(tmp, file);
}

async function readRecord<T>(file: string): Promise<T | undefined> {
  try {
    const stat = await fs.lstat(file);
    if (!stat.isFile() || stat.size > 16384) throw new Error("Metadati locali non validi.");
    return JSON.parse(await fs.readFile(file, "utf8")) as T;
  } catch (error) {
    if (missing(error)) return undefined;
    throw error;
  }
}

export class WorldCatalog {
  private queue: Promise<unknown> = Promise.resolve();
  private readonly root: string;
  private readonly engines: string;

  constructor(data: string, private readonly executable: string) {
    this.root = path.join(data, "world-catalog");
    this.engines = path.join(data, "archive-engines");
  }

  private ordered<T>(run: () => Promise<T>): Promise<T> {
    const result = this.queue.then(run);
    this.queue = result.catch(() => {});
    return result;
  }

  private async entry(id: unknown): Promise<string> {
    if (typeof id !== "string" || !worldId.test(id)) throw new Error("Identificatore del mondo non valido.");
    const entry = path.join(this.root, id);
    if (!(await fs.lstat(entry)).isDirectory()) throw new Error("Cartella del mondo non valida.");
    return entry;
  }

  private async archive(entry: string): Promise<string> {
    const meta = await this.metadata(entry);
    const archive = meta.archivePath ?? path.join(entry, "archive");
    if (!(await fs.lstat(archive)).isDirectory()) throw new Error("La cartella dell’archivio non è valida.");
    return archive;
  }

  private async command(executable: string, mode: "status" | "conclude", archive: string): Promise<string> {
    try {
      const { stdout } = await execute(executable, ["--archive", mode, archive], {
        timeout: mode === "status" ? 10000 : 180000, windowsHide: true,
      });
      return stdout;
    } catch (error) {
      const stderr = (error as { stderr?: string }).stderr?.trim();
      throw new Error(stderr || "Il motore non ha completato l’operazione. L’archivio è conservato.");
    }
  }

  private async status(entry: string, executable = this.executable): Promise<WorldStatus> {
    const status = JSON.parse(await this.command(executable, "status", await this.archive(entry))) as WorldStatus;
    const meta = await this.metadata(entry);
    // Older catalogs stored only the seed. Bind the first matching archive once.
    const seed = /^\d+$/.test(meta.seed) ? BigInt(meta.seed).toString() : meta.seed;
    if (!digest.test(status.world_id) || (meta.worldId !== undefined
      ? meta.worldId !== status.world_id
      : seed !== (status.seed ?? "—"))) {
      throw new Error("Identità dell’archivio diversa dal mondo registrato. Ripristina la cartella originale.");
    }
    if (meta.worldId === undefined) {
      await writeRecord(path.join(entry, "world.json"), { ...meta, worldId: status.world_id });
    }
    return status;
  }

  private async metadata(entry: string): Promise<Metadata> {
    const record = await readRecord<Metadata>(path.join(entry, "world.json"));
    if (!record || typeof record.name !== "string" || typeof record.seed !== "string" || !digest.test(record.executable)
      || (record.archivePath !== undefined && (typeof record.archivePath !== "string" || !path.isAbsolute(record.archivePath)))) {
      throw new Error("Metadati del mondo mancanti o non validi.");
    }
    return record;
  }

  private async connection(entry: string): Promise<Connection | undefined> {
    const record = await readRecord<ControlRecord>(path.join(entry, "runtime.json"));
    if (!record || !digest.test(record.token) || !worldId.test(record.launch)) return;
    const log = path.join(entry, `${record.launch}.log`);
    let text: string;
    try {
      const file = await fs.open(log, "r");
      try {
        const buffer = Buffer.alloc(65536);
        const { bytesRead } = await file.read(buffer, 0, buffer.length, 0);
        text = buffer.toString("utf8", 0, bytesRead);
      } finally { await file.close(); }
    } catch (error) { if (missing(error)) return; throw error; }
    const port = Number(text.match(/Saecula archive listening on http:\/\/127\.0\.0\.1:(\d+)/)?.[1]);
    if (!(port >= 1 && port <= 65535)) return;
    const connection = { port, token: record.token };
    try { await (await archiveRequest(connection, "status")).json(); return connection; } catch { return undefined; }
  }

  list(): Promise<CatalogWorld[]> {
    return this.ordered(async () => {
      await fs.mkdir(this.root, { recursive: true });
      const entries = (await fs.readdir(this.root, { withFileTypes: true })).filter((item) => item.isDirectory() && worldId.test(item.name));
      const worlds: CatalogWorld[] = [];
      for (const { name: id } of entries) {
        const entry = await this.entry(id);
        let meta: Metadata;
        try { meta = await this.metadata(entry); } catch { continue; }
        try {
          const status = await this.status(entry);
          worlds.push({ id, name: meta.name, seed: meta.seed, executable: meta.executable, status, reachable: status.state === "ACTIVE" && !!await this.connection(entry) });
        } catch (error) {
          worlds.push({ id, name: meta.name, seed: meta.seed, executable: meta.executable, reachable: false, problem: (error as Error).message });
        }
      }
      return worlds.sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));
    });
  }

  private async launch(entry: string, mode: ControlRecord["mode"], executable: string, seed?: string): Promise<Connection> {
    const launch = randomUUID();
    const token = randomBytes(32).toString("hex");
    const log = path.join(entry, `${launch}.log`);
    await writeRecord(path.join(entry, "runtime.json"), { launch, token, mode });
    const args = ["--archive", mode, mode === "create" ? path.join(entry, "archive") : await this.archive(entry)];
    if (seed !== undefined) args.push(seed);
    let startupError: Error | undefined;
    const fd = openSync(log, "wx", 0o600);
    try {
      const child = spawn(executable, args, {
        detached: true, windowsHide: true,
        stdio: ["ignore", fd, fd],
        env: { ...process.env, SAECULA_ARCHIVE_PORT: "0", SAECULA_ARCHIVE_TOKEN: token },
      });
      child.once("error", (error) => { startupError = error; });
      child.once("exit", (code) => { startupError ??= new Error(`Motore arrestato durante l’avvio (${code}).`); });
      child.unref();
    } finally { closeSync(fd); }
    const deadline = Date.now() + 60000;
    while (!startupError && Date.now() < deadline) {
      const connection = await this.connection(entry);
      if (connection) return connection;
      await delay(200);
    }
    const detail = (await fs.readFile(log, "utf8")).split(/\r?\n/).find((line) => line.startsWith("Saecula archive runtime stopped:"));
    throw new Error(detail || startupError?.message || "Il motore non ha risposto in tempo. Aggiorna il catalogo prima di riprovare.");
  }

  private async preserveEngine(): Promise<string> {
    const bytes = await fs.readFile(this.executable);
    const hash = createHash("sha256").update(bytes).digest("hex");
    await fs.mkdir(this.engines, { recursive: true });
    const stored = path.join(this.engines, `${hash}${path.extname(this.executable)}`);
    try { await fs.access(stored); } catch (error) {
      if (!missing(error)) throw error;
      const temp = `${stored}.${randomUUID()}.tmp`;
      const handle = await fs.open(temp, "wx", 0o700);
      try { await handle.writeFile(bytes); await handle.sync(); } finally { await handle.close(); }
      await fs.rename(temp, stored);
    }
    return hash;
  }

  private async preservedEngine(entry: string): Promise<string> {
    const { executable: expected } = await this.metadata(entry);
    const file = path.join(this.engines, `${expected}${path.extname(this.executable)}`);
    const actual = createHash("sha256").update(await fs.readFile(file)).digest("hex");
    if (actual !== expected || !(await this.status(entry, file)).engine_matches) {
      throw new Error("Il motore originale non corrisponde all’archivio. Conserva il mondo e recupera la build originale.");
    }
    return file;
  }

  create(value: unknown): Promise<{ id: string; connection: Connection }> {
    return this.ordered(async () => {
      const { name, seed } = (value ?? {}) as { name?: unknown; seed?: unknown };
      if (typeof name !== "string" || name.trim().length < 1 || name.trim().length > 80 || /[\u0000-\u001f]/.test(name)) {
        throw new Error("Inserisci un nome del mondo da 1 a 80 caratteri.");
      }
      if (typeof seed !== "string" || !/^\d{1,20}$/.test(seed) || BigInt(seed) > (1n << 64n) - 1n) {
        throw new Error("Inserisci un seed intero non negativo a 64 bit.");
      }
      const executable = await this.preserveEngine();
      await fs.mkdir(this.root, { recursive: true });
      for (const candidate of await fs.readdir(this.root, { withFileTypes: true })) {
        if (!candidate.isDirectory() || !worldId.test(candidate.name)) continue;
        const existing = await this.entry(candidate.name);
        const previous = await readRecord<Metadata>(path.join(existing, "world.json"));
        if (!previous || (previous.executable === executable && !previous.archivePath)) continue;
        let status: WorldStatus;
        try { status = await this.status(existing); } catch {
          throw new Error(`Aggiornamento bloccato. Verifica l’archivio di «${previous.name}» con il motore originale.`);
        }
        if (!status.engine_matches && status.state !== "CONCLUDED") {
          throw new Error(`Concludi «${previous.name}» prima di creare un mondo con il nuovo motore.`);
        }
      }
      const id = randomUUID();
      const entry = path.join(this.root, id);
      await fs.mkdir(entry);
      await writeRecord(path.join(entry, "world.json"), { name: name.trim(), seed, executable });
      const connection = await this.launch(entry, "create", this.executable, seed);
      try {
        await this.status(entry);
      } catch (error) {
        await archiveRequest(connection, "stop", "POST").catch(() => undefined);
        throw error;
      }
      return { id, connection };
    });
  }

  importArchive(directory: string): Promise<void> {
    return this.ordered(async () => {
      // Only a directory returned by the native chooser can reach this method.
      const archive = await fs.realpath(directory);
      if (!(await fs.lstat(archive)).isDirectory()) throw new Error("Seleziona la cartella di un archivio Saecula.");
      const raw = await this.command(this.executable, "status", archive);
      const status = JSON.parse(raw) as WorldStatus;
      const seed = status.seed ?? "—";
      await fs.mkdir(this.root, { recursive: true });
      for (const candidate of await fs.readdir(this.root, { withFileTypes: true })) {
        if (!candidate.isDirectory() || !worldId.test(candidate.name)) continue;
        const entry = await this.entry(candidate.name);
        const saved = await this.metadata(entry);
        const existing = saved.archivePath ?? path.join(entry, "archive");
        if (path.relative(existing, archive) === "") return;
      }
      const executable = await this.preserveEngine();
      const entry = path.join(this.root, randomUUID());
      await fs.mkdir(entry);
      await writeRecord(path.join(entry, "world.json"), {
        name: path.basename(archive) || status.world_id.slice(0, 12), seed, executable, archivePath: archive, worldId: status.world_id,
      });
    });
  }

  open(id: unknown, resume: boolean): Promise<Connection> {
    return this.ordered(async () => {
      const entry = await this.entry(id);
      const status = await this.status(entry);
      if (resume && (status.state === "CONCLUDED" || !status.engine_matches)) {
        throw new Error("Questo mondo può essere consultato o concluso con il motore originale. Crea un nuovo mondo per usare il motore attuale.");
      }
      const existing = await this.connection(entry);
      if (status.state === "ACTIVE") {
        if (!existing) throw new Error("Un processo esterno ha il controllo del mondo. Sospendilo prima di aprirlo qui.");
        return existing;
      }
      if (existing && !resume) return existing;
      if (existing) await archiveRequest(existing, "stop", "POST");
      return this.launch(entry, resume ? "resume" : "observe", this.executable);
    });
  }

  conclude(id: unknown): Promise<void> {
    return this.ordered(async () => {
      const entry = await this.entry(id);
      const status = await this.status(entry);
      const existing = await this.connection(entry);
      if (status.state === "ACTIVE" && !existing) throw new Error("Sospendi il processo esterno prima di concludere il mondo.");
      if (existing) {
        await archiveRequest(existing, "stop", "POST");
        await this.status(entry);
      }
      const archive = await this.archive(entry);
      if (status.engine_matches) {
        await this.command(this.executable, "conclude", archive);
      } else {
        // Prefer the verified original when retained. It can recover a durable tail before sealing.
        const original = await this.preservedEngine(entry).catch(() => undefined);
        if (original) {
          await this.command(original, "conclude", archive);
        } else {
          // A different engine can seal an already aligned archive without replaying it.
          try { await this.command(this.executable, "conclude", archive); }
          catch (error) {
            if (!/original (?:engine|executable).*recover/i.test(String(error))) throw error;
            throw new Error("Conclusione bloccata. Ripristina la build originale per recuperare gli ultimi eventi registrati.");
          }
        }
      }
    });
  }
}
