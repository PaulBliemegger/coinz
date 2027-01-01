import { spawn, spawnSync } from 'node:child_process';
import { closeSync, mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const root = resolve('..');
const binary = join(root, 'target/release/coinz');
const data = mkdtempSync(join(tmpdir(), 'coinz-e2e-'));
// Keep the synthetic fixture bounded on hosts reporting a large CPU count.
const testEnv = { ...process.env, TOKIO_WORKER_THREADS: '2' };
const passwordFile = join(data, 'synthetic-password');
writeFileSync(passwordFile, 'synthetic-browser-password\n', { mode: 0o600 });
const projects = ['desktop', 'phone'];
const regularUsers = projects.flatMap((project) =>
  [
    'long-plan',
    'queue',
    'focus-run',
    'acceptance-two',
    'pins',
    'list',
    'list-index',
    'advice',
    'navigation',
    'synthetic-household-account-with-a-deliberately-long-display-name',
    'transfer',
    'user',
    'keyboard',
    'label-colours',
    'refund',
    'backup',
    'settings-source',
    'settings-restore',
  ].map((suffix) => `${project}-${suffix}`),
);
const firstRunUsers = projects.flatMap((project) =>
  [
    'large',
    'regional',
    'palette',
    'empty',
    'starters',
    'restore-entry',
    'restore-overview',
    'existing',
  ].map((suffix) => `${project}-setup-${suffix}`),
);
for (const username of [...regularUsers, ...firstRunUsers]) {
  const passwordInput = openSync(passwordFile, 'r');
  const result = spawnSync(
    binary,
    ['--data-dir', data, 'create-user', username, '--password-stdin'],
    {
      stdio: [passwordInput, 'pipe', 'pipe'],
      encoding: 'utf8',
      timeout: 10_000,
      env: testEnv,
    },
  );
  closeSync(passwordInput);
  if (result.status !== 0) {
    rmSync(data, { recursive: true, force: true });
    throw new Error(
      result.stderr || result.error?.message || 'Could not create browser-test user.',
    );
  }
}
// Standard journeys use accounts that have already finished setup. First-run journeys own separate users.
const database = new DatabaseSync(join(data, 'coinz.sqlite3'));
const finishSetup = database.prepare(
  `INSERT INTO account_onboarding(user_id,step,deferred)
   SELECT id,'complete',0 FROM users WHERE username=?`,
);
for (const username of regularUsers) finishSetup.run(username);
database.exec(`
  INSERT INTO transaction_sources(id,user_id,name) SELECT username,id,'Wallet' FROM users WHERE username LIKE '%-keyboard';
  INSERT INTO classifications(id,user_id,kind,name,name_key,color)
  SELECT username,id,'category','Food','food','sage' FROM users WHERE username LIKE '%-keyboard'
  UNION ALL SELECT username || '-label',id,'label','Trip','trip','blue' FROM users WHERE username LIKE '%-keyboard';
  INSERT INTO classifications(id,user_id,kind,name,name_key,color)
  SELECT username,id,'category','Existing groceries','existing groceries','sage'
  FROM users WHERE username LIKE '%-setup-existing';
  INSERT INTO transactions(id,user_id,date,description,amount_cents,origin)
  SELECT username,id,'2026-03-01','Existing synthetic purchase',-1200,'manual'
  FROM users WHERE username LIKE '%-setup-existing';
`);
const target = database.prepare(`INSERT INTO classifications(id,user_id,kind,name,name_key,color)
SELECT username||?,id,'category',?,?,'sage' FROM users WHERE username LIKE '%-long-plan'`);
for (let i = 1; i <= 40; i++) target.run(String(i), 'Fixture ' + i, 'fixture ' + i);
database.close();
const child = spawn(binary, ['serve'], {
  cwd: root,
  stdio: 'inherit',
  env: {
    ...testEnv,
    COINZ_DATA_DIR: data,
    COINZ_BIND: '127.0.0.1:4100',
    COINZ_ORIGIN: 'http://127.0.0.1:4100',
    COINZ_STATIC_DIR: join(root, 'frontend/build'),
  },
});
let stopping = false;
for (const signal of ['SIGINT', 'SIGTERM'])
  process.on(signal, () => {
    stopping = true;
    child.kill('SIGINT');
  });
child.on('exit', (code) => {
  rmSync(data, { recursive: true, force: true });
  process.exit(stopping ? 0 : (code ?? 1));
});
