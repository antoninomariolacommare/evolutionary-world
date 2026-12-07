const assert = require('node:assert/strict');
const { spawn, spawnSync } = require('node:child_process');
const { once } = require('node:events');
const { mkdtempSync, readdirSync, readFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const distribution = path.resolve(process.argv[2] ?? 'apps/desktop/out/saecula-alpha/win-unpacked');
const reopenedDistribution = process.argv[3] && process.argv[3] !== '--endurance' ? path.resolve(process.argv[3]) : distribution;
const profile = mkdtempSync(path.join(tmpdir(), 'saecula-catalog-smoke-'));
const catalog = path.join(profile, 'world-catalog');
const engine = path.join(distribution, 'resources/bin/simulation-rs.exe');
const env = { ...process.env };
delete env.SAECULA_ARCHIVE_PORT;
delete env.SAECULA_ARCHIVE_TOKEN;
let desktop;

async function until(read, description) {
  for (let attempt = 0; attempt < 160; attempt += 1) {
    const result = await read();
    if (result) return result;
    await delay(250);
  }
  throw new Error(`Timed out: ${description}`);
}

async function launch(location = distribution) {
  desktop = spawn(path.join(location, 'Saecula.exe'), [
    `--user-data-dir=${profile}`, '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0',
    '--proxy-server=http://127.0.0.1:9',
  ], { env, windowsHide: false });
  let log = '';
  desktop.stderr.on('data', (chunk) => { log += chunk; });
  const port = await until(() => log.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)/)?.[1], 'debug port');
  const target = await until(async () => {
    const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    return pages.find((page) => page.url.endsWith('/renderer/index.html'));
  }, 'observer document');
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  let id = 0;
  async function evaluate(expression) {
    const sequence = ++id;
    return new Promise((resolve, reject) => {
      function receive({ data }) {
        const reply = JSON.parse(data);
        if (reply.id !== sequence) return;
        socket.removeEventListener('message', receive);
        if (reply.error || reply.result.exceptionDetails) reject(new Error(JSON.stringify(reply)));
        else resolve(reply.result.result.value);
      }
      socket.addEventListener('message', receive);
      socket.send(JSON.stringify({ id: sequence, method: 'Runtime.evaluate', params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  }
  return {
    evaluate,
    wait: (expression) => until(() => evaluate(expression), expression),
    async close() {
      const exit = once(desktop, 'exit');
      socket.send(JSON.stringify({ id: ++id, method: 'Browser.close' }));
      assert.equal((await exit)[0], 0);
      socket.close();
      desktop = undefined;
    },
  };
}

const catalogVisible = `!!document.querySelector('.saecula-catalog form')`;
const mapVisible = `!!document.querySelector('.saecula-observer-map canvas')`;
const buttons = (selector, text) => `[...document.querySelectorAll(${JSON.stringify(selector)})].find(b => ${text}.test(b.textContent) && !b.disabled)`;
async function click(ui, selector, text) {
  const button = buttons(selector, text);
  await ui.wait(`!!${button}`);
  await ui.evaluate(`${button}.click()`);
}

async function create(ui, name, seed) {
  await ui.wait(catalogVisible);
  await ui.evaluate(`(() => {
    const inputs = document.querySelectorAll('.saecula-catalog input');
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    [${JSON.stringify(name)}, ${JSON.stringify(seed)}].forEach((value, i) => {
      set.call(inputs[i], value);
      inputs[i].dispatchEvent(new Event('input', { bubbles: true }));
    });
  })()`);
  await click(ui, '.saecula-catalog form button', '/Crea mondo|Create world/');
  await ui.wait(mapVisible);
}

function nativeStatus(name) {
  const id = readdirSync(catalog).find((candidate) => JSON.parse(readFileSync(path.join(catalog, candidate, 'world.json'), 'utf8')).name === name);
  const result = spawnSync(engine, ['--archive', 'status', path.join(catalog, id, 'archive')], { encoding: 'utf8', windowsHide: true });
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout);
}

async function endurance() {
  const fs = require('node:fs');
  const { DatabaseSync } = require('node:sqlite');
  let ui = await launch();
  await create(ui, 'Endurance', '42');
  const entry = path.join(catalog, readdirSync(catalog)[0]);
  const archive = path.join(entry, 'archive');
  const record = JSON.parse(readFileSync(path.join(entry, 'runtime.json')));
  const port = readFileSync(path.join(entry, record.launch + '.log'), 'utf8').match(/127\.0\.0\.1:(\d+)/)[1];
  const get = async route => {
    const r = await fetch('http://127.0.0.1:' + port + '/saecula/v1/' + route, {
      headers: { Authorization: 'Bearer ' + record.token }, signal: AbortSignal.timeout(10000),
    });
    assert.equal(r.status, 200);
    return r.json();
  };
  const start = performance.now();
  let previous = -1;
  for (;;) {
    const elapsed = (performance.now() - start) / 1000;
    if (elapsed >= 1200 && elapsed < 1800 && ui) { await ui.close(); ui = null; }
    if (elapsed >= 1800 && !ui) {
      ui = await launch();
      await click(ui, '.saecula-worlds button', '/^Apri$|^Open$/');
      await ui.wait(mapVisible);
    }
    const t = performance.now();
    const status = await get('status');
    await get('individuals?limit=25');
    const apiMs = performance.now() - t;
    const u = performance.now();
    if (ui) assert.equal(await ui.evaluate('window.saeculaObserver.runtime().then(s => !s.paused && ' + mapVisible + ')'), true);
    const uiMs = ui ? performance.now() - u : null;
    const ps = spawnSync('powershell.exe', ['-NoProfile', '-Command', [
      '$p=Get-CimInstance Win32_Process | Where-Object {$_.CommandLine -like ("*"+$env:QA_PROFILE+"*") -and $_.Name -like "*.exe"}',
      'Get-Process -Id $p.ProcessId | Select-Object ProcessName,Id,CPU,WorkingSet64 | ConvertTo-Json -Compress',
    ].join(';')], { env: { ...env, QA_PROFILE: profile }, encoding: 'utf8', windowsHide: true });
    const processes = [JSON.parse(ps.stdout)].flat();
    assert.ok(processes.some(p => p.ProcessName === 'simulation-rs' && p.WorkingSet64 > 0 && Number.isFinite(p.CPU)));
    const db = new DatabaseSync(path.join(archive, 'world.sqlite'), { readOnly: true, timeout: 5000 });
    let events;
    try { events = db.prepare('SELECT kind,count(*) n FROM events GROUP BY kind').all(); }
    finally { db.close(); }
    const bytes = readdirSync(archive, { recursive: true, withFileTypes: true }).reduce((sum, file) =>
      sum + (file.isFile() ? fs.statSync(path.join(file.parentPath, file.name), { throwIfNoEntry: false })?.size || 0 : 0), 0);
    const disk = fs.statfsSync(archive);
    const tick = status.durable_tick;
    console.log(JSON.stringify({ utc: new Date(), elapsed, tick, events, bytes, free: disk.bavail * disk.bsize, apiMs, uiMs, processes }));
    assert.ok(tick > previous);
    previous = tick;
    if (elapsed >= 3630) break;
    await delay(30000);
  }
  await click(ui, '.saecula-observer-controls button', '/Sospendi mondo|Suspend world/');
  await until(() => nativeStatus('Endurance').state === 'SUSPENDED', 'final suspension');
  await ui.close();
  console.log(JSON.stringify(nativeStatus('Endurance')));
}


async function main() {
  if (process.argv.includes('--endurance')) return endurance();
  let ui = await launch();
  await ui.wait(catalogVisible);
  assert.equal(await ui.evaluate(`window.saeculaObserver.openWorld('invalid-id', false).then(() => false, () => true)`), true);
  await create(ui, 'Aurora', '42');
  await ui.wait(`!document.querySelector('.saecula-observer-controls select').disabled`);
  await ui.evaluate(`(() => {
    const speed = document.querySelector('.saecula-observer-controls select');
    speed.value = '2';
    speed.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await ui.wait(`window.saeculaObserver.runtime().then(state => state.speed === 2)`);
  await click(ui, '.saecula-observer-controls button', '/^Pausa$|^Pause$/');
  await ui.wait(`window.saeculaObserver.runtime().then(state => state.paused)`);
  await click(ui, '.saecula-observer-controls button', '/^Continua$|^Continue$/');
  await ui.wait(`window.saeculaObserver.runtime().then(state => !state.paused)`);
  await ui.wait(`document.querySelectorAll('.saecula-observer-archive li').length > 0`);
  await ui.evaluate(`document.querySelector('.saecula-observer-archive li button').click()`);
  await ui.wait(`!!document.querySelector('.saecula-live-person')`);
  await click(ui, '.saecula-history-tabs button', '/Comunità|Communities/');
  await ui.wait(`!!document.querySelector('.saecula-observer-archive ul li button')`);
  await ui.evaluate(`document.querySelector('.saecula-observer-archive ul li button').click()`);
  await click(ui, '.saecula-observer-archive nav button', '/Conflitti|Conflicts/');
  await click(ui, '.saecula-observer-controls button', '/Torna ai mondi|Back to worlds/');
  await create(ui, 'Vespro', '18446744073709551615');
  assert.notEqual(nativeStatus('Aurora').world_id, nativeStatus('Vespro').world_id);
  assert.equal(nativeStatus('Vespro').seed, '18446744073709551615');
  await click(ui, '.saecula-observer-controls button', '/Sospendi mondo|Suspend world/');
  await until(() => nativeStatus('Vespro').state === 'SUSPENDED', 'suspend from the observer');
  await click(ui, '.saecula-observer-controls button', '/Torna ai mondi|Back to worlds/');
  await ui.wait(catalogVisible);
  const last = nativeStatus('Aurora').durable_tick;
  await ui.close();
  await until(() => nativeStatus('Aurora').durable_tick > last, 'continue after the window closes');
  ui = await launch(reopenedDistribution);
  await ui.wait(catalogVisible);
  const row = (name) => `[...document.querySelectorAll('.saecula-worlds > li')].find(row => row.querySelector('h3').textContent === '${name}')`;
  async function clickVespro(label) {
    const button = `[...(${row('Vespro')}?.querySelectorAll('button') ?? [])].find(b => ${label}.test(b.textContent) && !b.disabled)`;
    await ui.wait(`!!${button}`);
    await ui.evaluate(`${button}.click()`);
  }
  await create(ui, 'Twin', '18446744073709551615');
  await click(ui, '.saecula-observer-controls button', '/Arresta motore|Stop engine/');
  await ui.wait(catalogVisible);
  await clickVespro('/^Riprendi$|^Resume$/');
  await ui.wait(mapVisible);
  await click(ui, '.saecula-observer-controls button', '/Arresta motore|Stop engine/');
  await ui.wait(catalogVisible);
  await clickVespro('/^Concludi$|^Conclude$/');
  // Substitute a different suspended world after the confirmation prompt appears.
  const archiveFor = name => path.join(catalog, readdirSync(catalog).find(id =>
    JSON.parse(readFileSync(path.join(catalog, id, 'world.json'), 'utf8')).name === name), 'archive');
  const original = archiveFor('Vespro');
  const twin = archiveFor('Twin');
  const parked = path.join(profile, 'parked');
  const { renameSync } = require('node:fs');
  renameSync(original, parked);
  renameSync(twin, original);
  try {
    await click(ui, '.saecula-worlds button', '/Concludi definitivamente|Conclude permanently/');
    await ui.wait("/identità/i.test(document.querySelector('[role=alert]')?.textContent)");
    assert.equal(nativeStatus('Vespro').state, 'SUSPENDED');
  } finally {
    renameSync(original, twin);
    renameSync(parked, original);
  }
  await click(ui, '.saecula-worlds button', '/Concludi definitivamente|Conclude permanently/');
  await until(() => nativeStatus('Vespro').state === 'CONCLUDED', 'permanent conclusion');
  await clickVespro('/^Apri$|^Open$/');
  await ui.wait(`document.querySelectorAll('.saecula-observer-archive li').length > 0`);
  assert.equal(await ui.evaluate(`!!document.querySelector('.saecula-observer-map canvas')`), false);
  await ui.evaluate(`document.querySelector('.saecula-observer-archive li button').click()`);
  await ui.wait(`!!document.querySelector('.saecula-person section li strong')`);
  assert.equal(await ui.evaluate(`!!document.querySelector('.saecula-live-person')`), false);
  await ui.close();
  console.log(JSON.stringify({ result: 'pass', relocated: distribution !== reopenedDistribution, continuedAt: last }));
}

const timeout = setTimeout(() => { desktop?.kill(); process.exit(1); }, process.argv.includes('--endurance') ? 4200000 : 180000);

main().catch((error) => { console.error(error); process.exitCode = 1; })
  .finally(async () => {
    clearTimeout(timeout);
    desktop?.kill();
    let entries = [];
    try { entries = readdirSync(catalog, { withFileTypes: true }); } catch { /* Startup may have failed before catalog initialization. */ }
    for (const id of entries.filter((entry) => entry.isDirectory()).map((entry) => entry.name)) {
      try {
        const entry = path.join(catalog, id);
        const { launch, token } = JSON.parse(readFileSync(path.join(entry, 'runtime.json'), 'utf8'));
        const log = readFileSync(path.join(entry, `${launch}.log`), 'utf8');
        const port = log.match(/Saecula archive listening on http:\/\/127\.0\.0\.1:(\d+)/)?.[1];
        if (port) await fetch(`http://127.0.0.1:${port}/saecula/v1/stop`, { method: 'POST', headers: { Authorization: `Bearer ${token}` }, signal: AbortSignal.timeout(10000) });
      } catch { /* The disposable process may already be stopped. */ }
    }
  });
