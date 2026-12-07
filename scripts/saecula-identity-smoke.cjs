const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { tmpdir } = require('node:os');
const { WorldCatalog, archiveRequest } = require('../apps/desktop/dist/main/saecula-catalog.js');

async function main() {
  const root = await fs.mkdtemp(path.join(tmpdir(), 'saecula-identity-'));
  const engine = path.resolve(process.argv[2] ?? 'target/release/simulation-rs.exe');
  const catalog = new WorldCatalog(root, engine);
  async function create(name) {
    const { id, connection } = await catalog.create({ name, seed: '42' });
    await archiveRequest(connection, 'stop', 'POST');
    return { id, archive: path.join(root, 'world-catalog', id, 'archive') };
  }
  const a = await create('A');
  const b = await create('B');
  const linked = new WorldCatalog(path.join(root, 'linked'), engine);
  await linked.importArchive(a.archive);
  const [link] = await linked.list();
  const parked = path.join(root, 'parked');
  await fs.rename(a.archive, parked);
  await fs.rename(b.archive, a.archive);
  try {
    await assert.rejects(linked.conclude(link.id), /identità/i);
    await assert.rejects(catalog.conclude(a.id), /identità/i);
    await assert.rejects(linked.open(link.id, true), /identità/i);
    assert.match((await linked.list())[0].problem, /identità/i);
  } finally {
    await fs.rename(a.archive, b.archive);
    await fs.rename(parked, a.archive);
    console.log((await catalog.list()).map(w => [w.name, w.status?.state]));
  }
  assert.ok((await catalog.list()).every(w => w.status?.state === 'SUSPENDED'));
  // Simulate a pre-QA catalog entry and verify one-time binding, including padded seeds.
  const file = path.join(root, 'world-catalog', a.id, 'world.json');
  const legacy = JSON.parse(await fs.readFile(file, 'utf8'));
  const expected = legacy.worldId;
  assert.ok(expected);
  delete legacy.worldId;
  await fs.writeFile(file, JSON.stringify({ ...legacy, seed: '43' }));
  await assert.rejects(catalog.conclude(a.id), /identità/i);
  await fs.writeFile(file, JSON.stringify({ ...legacy, seed: '0042' }));
  await catalog.list();
  assert.equal(JSON.parse(await fs.readFile(file, 'utf8')).worldId, expected);
  await linked.conclude(link.id);
  assert.equal((await linked.list())[0].status.state, 'CONCLUDED');
  console.log('Archive identity checks passed');
}
main().catch(error => { console.error(error); process.exitCode = 1; });

