const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { randomBytes } = require('node:crypto');
const { once } = require('node:events');
const { mkdtempSync, readdirSync, renameSync } = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const { WorldCatalog, archiveRequest } = require('../apps/desktop/dist/main/saecula-catalog.js');

const original = path.resolve(process.argv[2] ?? 'target/release/simulation-rs.exe');
const newer = path.resolve(process.argv[3] ?? 'target/saecula-incompatible/release/simulation-rs.exe');
const root = mkdtempSync(path.join(tmpdir(), 'saecula-update-smoke-'));
const archive = path.join(root, 'Unsealed archive');
const profile = path.join(root, 'Profile');

async function main() {
  const token = randomBytes(32).toString('hex');
  const writer = spawn(original, ['--archive', 'create', archive, '42'], {
    windowsHide: true,
    env: { ...process.env, SAECULA_ARCHIVE_PORT: '0', SAECULA_ARCHIVE_TOKEN: token },
  });
  let log = '';
  writer.stdout.on('data', (chunk) => { log += chunk; });
  writer.stderr.on('data', (chunk) => { log += chunk; });
  let before;
  try {
    for (let attempt = 0; attempt < 160; attempt += 1) {
      const port = Number(log.match(/Saecula archive listening on http:\/\/127\.0\.0\.1:(\d+)/)?.[1]);
      if (port) before = await (await archiveRequest({ port, token }, 'status')).json();
      if (before?.durable_tick >= 4) break;
      if (writer.exitCode !== null) throw new Error(log);
      await delay(250);
    }
    assert.ok(before?.durable_tick >= 4);
  } finally {
    if (writer.exitCode === null && writer.signalCode === null) {
      const exited = once(writer, 'exit');
      writer.kill('SIGKILL');
      await exited;
    }
  }

  const originalCatalog = new WorldCatalog(profile, original);
  await originalCatalog.importArchive(archive);
  const [entry] = await originalCatalog.list();
  assert.equal(entry.status.engine_matches, true);
  const catalog = new WorldCatalog(profile, newer);
  const [incompatible] = await catalog.list();
  assert.equal(incompatible.status.engine_matches, false);
  assert.equal(incompatible.status.engine_id, before.engine_id);
  await assert.rejects(() => catalog.open(entry.id, true), /motore originale/);
  await assert.rejects(() => catalog.create({ name: 'Later', seed: '55' }), /prima di creare/);

  const engines = path.join(profile, 'archive-engines');
  const originalCopy = path.join(engines, `${entry.executable}${path.extname(original)}`);
  const parked = `${originalCopy}.parked`;
  renameSync(originalCopy, parked);
  try {
    await assert.rejects(() => catalog.conclude(entry.id), /Conclusione bloccata/);
    const [preserved] = await catalog.list();
    assert.equal(preserved.status.state, 'SUSPENDED');
    assert.equal(preserved.status.durable_tick, incompatible.status.durable_tick);
  } finally { renameSync(parked, originalCopy); }

  await catalog.conclude(entry.id);
  const [concluded] = await catalog.list();
  assert.equal(concluded.status.state, 'CONCLUDED');
  assert.equal(concluded.status.engine_id, before.engine_id);
  assert.equal(concluded.status.durable_tick, incompatible.status.durable_tick);
  const next = await catalog.create({ name: 'Later', seed: '55' });
  try {
    const status = await (await archiveRequest(next.connection, 'status')).json();
    assert.notEqual(status.engine_id, before.engine_id);
    assert.notEqual(status.world_id, before.world_id);
  } finally { await archiveRequest(next.connection, 'stop', 'POST'); }
  assert.equal(readdirSync(path.join(profile, 'world-catalog')).length, 2);
  console.log(JSON.stringify({ result: 'pass', previousEngine: before.engine_id, sealedAt: concluded.status.durable_tick }));
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
