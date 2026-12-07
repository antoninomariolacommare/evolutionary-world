const assert = require('node:assert/strict');
const { spawn, spawnSync } = require('node:child_process');
const { randomBytes } = require('node:crypto');
const { once } = require('node:events');
const { mkdtempSync, mkdirSync } = require('node:fs');
const path = require('node:path');
const { tmpdir } = require('node:os');
const { setTimeout: delay } = require('node:timers/promises');

const workspace = path.resolve(__dirname, '..');
const testRoot = mkdtempSync(path.join(tmpdir(), 'saecula-runtime-'));
const world = path.join(testRoot, 'Disposable world');
const executable = process.platform === 'win32' ? '.exe' : '';
const server = path.join(workspace, 'target', 'release', 'simulation-rs' + executable);
const headless = path.join(workspace, 'target', 'release', 'headless' + executable);
const token = randomBytes(32).toString('hex');
const env = { ...process.env, SAECULA_ARCHIVE_TOKEN: token, SAECULA_ARCHIVE_PORT: '0' };
const children = [];

function cli(binary, args) {
  return spawnSync(binary, args, { env, encoding: 'utf8', windowsHide: true, timeout: 30000 });
}

async function start(...args) {
  const child = spawn(server, ['--archive', ...args], { env, windowsHide: true });
  children.push(child);
  let output = '';
  child.stdout.on('data', chunk => { output += chunk; });
  child.stderr.on('data', chunk => { output += chunk; });
  for (let attempt = 0; attempt < 120; attempt += 1) {
    const url = output.match(/Saecula archive listening on (http:\/\/127\.0\.0\.1:\d+)/)?.[1];
    if (url) return { child, url: `${url}/saecula/v1` };
    if (child.exitCode !== null) break;
    await delay(250);
  }
  throw new Error(`archive startup failed: ${output}`);
}

async function request(runtime, route, { method = 'GET', body, status = 200, auth = true } = {}) {
  const headers = auth ? { Authorization: `Bearer ${token}` } : {};
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const response = await fetch(`${runtime.url}/${route}`, {
    method, headers, body: JSON.stringify(body), signal: AbortSignal.timeout(10000),
  });
  if (response.status !== status) {
    const detail = (await response.text()).slice(0, 250);
    assert.equal(response.status, status, `${method} ${route}: ${detail}`);
  }
  return response;
}

async function failedCheckpoint() {
  const fs = require('node:fs');
  const dir = path.join(testRoot, 'Blocked checkpoint');
  const runtime = await start('create', dir, '42');
  await delay(500);
  await request(runtime, 'runtime', { method: 'POST', body: { control: 'pause' } });
  const before = await (await request(runtime, 'status')).json();
  const checkpoints = path.join(dir, 'checkpoints');
  const parked = path.join(dir, 'saved-checkpoints');
  fs.renameSync(checkpoints, parked);
  fs.writeFileSync(checkpoints, 'Simulated unavailable checkpoint directory', { flag: 'wx' });
  try {
    await request(runtime, 'suspend', { method: 'POST', status: 500 });
    assert.equal((await (await request(runtime, 'runtime')).json()).active, false);
  } finally {
    fs.unlinkSync(checkpoints);
    fs.renameSync(parked, checkpoints);
  }
  await request(runtime, 'stop', { method: 'POST', status: 204 });
  const resumed = await start('resume', dir);
  const checkpoint = await (await request(resumed, 'suspend', { method: 'POST' })).json();
  assert.ok(checkpoint.tick >= before.durable_tick);
  await request(resumed, 'stop', { method: 'POST', status: 204 });
}

async function main() {
  await failedCheckpoint();
  const runtime = await start('create', world, '42');
  const initial = await (await request(runtime, 'status')).json();
  assert.equal(initial.state, 'ACTIVE');
  assert.equal(initial.initial.seed, 42);
  assert.equal(initial.seed, '42');
  assert.equal(initial.engine_matches, true);
  assert.equal(initial.origin, 'initial_census');
  const people = await (await request(runtime, 'individuals?limit=2')).json();
  assert.equal(people.length, 2);
  const personRoute = `individuals/${encodeURIComponent(people[0].individual.id)}`;
  const person = await (await request(runtime, personRoute)).json();
  assert.deepEqual(person.first, people[0]);
  assert.deepEqual(person.parents, []);
  assert.deepEqual(await (await request(runtime, `${personRoute}/children`)).json(), []);
  const firstEvent = await (await request(runtime, `${personRoute}/events?domain=vital&limit=1`)).json();
  assert.deepEqual(firstEvent, { available: true, items: [{ sequence: 0, ordinal: firstEvent.items[0].ordinal, observation: people[0] }] });
  await request(runtime, `${personRoute}/events?domain=vital&after_sequence=0`, { status: 400 });
  const social = await (await request(runtime, `${personRoute}/events?domain=social`)).json();
  assert.equal(social.available, true);
  assert.ok(Array.isArray(social.items));
  assert.equal(await (await request(runtime, 'individuals/no-record')).json(), null);
  await request(runtime, 'individuals?limit=101', { status: 400 });
  const next = await (await request(runtime, `individuals?limit=2&after=${encodeURIComponent(people[1].individual.id)}`)).json();
  assert.ok(next.length > 0);
  assert.notEqual(next[0].individual.id, people[0].individual.id);
  const frame = await request(runtime, 'snapshot');
  assert.equal(frame.headers.get('content-type'), 'application/msgpack');
  assert.ok((await frame.arrayBuffer()).byteLength > 1000);
  await request(runtime, 'suspend', { method: 'POST', auth: false, status: 401 });
  const duplicate = cli(server, ['--archive', 'resume', world]);
  assert.equal(duplicate.status, 1);
  assert.match(duplicate.stderr, /writer|lock/i);
  const existing = path.join(testRoot, 'existing');
  mkdirSync(existing);
  assert.equal(cli(server, ['--archive', 'create', existing, '5']).status, 1);
  await request(runtime, 'runtime', { method: 'POST', body: { control: 'pause' } });
  const paused = await (await request(runtime, 'status')).json();
  await delay(450);
  assert.equal((await (await request(runtime, 'status')).json()).durable_tick, paused.durable_tick);
  await request(runtime, 'runtime', { method: 'POST', body: { control: 'speed', mult: 4 } });
  await request(runtime, 'runtime', { method: 'POST', body: { control: 'resume' } });
  await delay(600);
  const checkpoint = await (await request(runtime, 'suspend', { method: 'POST' })).json();
  assert.ok(checkpoint.tick > paused.durable_tick);
  assert.equal((await (await request(runtime, 'status')).json()).state, 'SUSPENDED');
  await request(runtime, 'snapshot', { status: 409 });

  const resumed = await start('resume', world);
  await delay(500);
  const continued = await (await request(resumed, 'status')).json();
  assert.equal(continued.world_id, initial.world_id);
  assert.ok(continued.durable_tick > checkpoint.tick);
  const secondCheckpoint = await (await request(resumed, 'suspend', { method: 'POST' })).json();
  assert.ok(secondCheckpoint.tick >= continued.durable_tick);
  const conclusion = cli(headless, ['history', 'conclude', world, '--reason', 'disposable smoke test']);
  assert.equal(conclusion.status, 0, conclusion.stderr);
  assert.equal((await (await request(runtime, 'status')).json()).state, 'CONCLUDED');
  assert.equal((await (await request(runtime, 'individuals?limit=1')).json()).length, 1);
  assert.equal(cli(server, ['--archive', 'resume', world]).status, 1);
  const archived = await start('observe', world);
  assert.equal((await (await request(archived, 'status')).json()).state, 'CONCLUDED');
  assert.deepEqual(await (await request(archived, 'individuals?limit=2')).json(), people);
  assert.deepEqual(await (await request(archived, personRoute)).json(), person);
  await request(archived, 'runtime', { method: 'POST', body: { control: 'resume' }, status: 409 });
  await request(archived, 'stop', { method: 'POST', auth: false, status: 401 });
  await request(archived, 'stop', { method: 'POST', status: 204 });
  for (let attempt = 0; archived.child.exitCode === null && attempt < 30; attempt += 1) await delay(100);
  assert.equal(archived.child.exitCode, 0);

  const interruptedWorld = path.join(testRoot, 'Interrupted world');
  const interrupted = await start('create', interruptedWorld, '42');
  await delay(700);
  const beforeCrash = await (await request(interrupted, 'status')).json();
  assert.ok(beforeCrash.durable_tick > 0);
  const interruptedExit = once(interrupted.child, 'exit');
  interrupted.child.kill('SIGKILL');
  await interruptedExit;
  const recovered = await start('resume', interruptedWorld);
  const afterCrash = await (await request(recovered, 'status')).json();
  assert.equal(afterCrash.world_id, beforeCrash.world_id);
  assert.ok(afterCrash.durable_tick >= beforeCrash.durable_tick);
  const recoveredCheckpoint = await (await request(recovered, 'suspend', { method: 'POST' })).json();
  const reference = cli(headless, ['history', 'create', path.join(testRoot, 'Continuous reference'),
    '--seed', '42', '--ticks', String(recoveredCheckpoint.tick)]);
  assert.equal(reference.status, 0, reference.stderr);
  const expected = JSON.parse(reference.stdout).checkpoint;
  assert.equal(recoveredCheckpoint.sha256, expected.sha256);
  assert.equal(recoveredCheckpoint.batch_digest, expected.batch_digest);
  console.log(JSON.stringify({ suite: 'archive-runtime', engine: initial.engine_id, pausedAt: paused.durable_tick, suspendedAt: checkpoint.tick, concludedAt: secondCheckpoint.tick, recoveredAt: recoveredCheckpoint.tick, result: 'pass' }));
}

main().catch(error => { console.error(error); process.exitCode = 1; })
  .finally(() => { for (const child of children) child.kill(); });
