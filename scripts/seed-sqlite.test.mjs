import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { buildSeedBackup } from './seed-data.mjs';
import { createSqliteSeed } from './seed-sqlite.mjs';

async function temporaryDirectory() {
  return fs.mkdtemp(path.join(os.tmpdir(), 'vxp-sqlite-seed-'));
}

test('importa un Backup a SQLite y conserva historial y secundarias', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({
    now: new Date('2026-12-18T12:00:00.000Z'), days: 30, secondaryCount: 2
  });
  let db;
  try {
    const result = await createSqliteSeed({ backup, output, secondaryCount: 2 });
    assert.equal(result.totals.sales, backup.sales.length);
    assert.equal(result.totals.users, 6);
    assert.equal(result.secondaryUsers, 2);
    db = new DatabaseSync(output);
    assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM sale_metadata').get().count, backup.sales.length);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM users WHERE username LIKE \'secundaria-%\'').get().count, 2);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM users WHERE active = 1').get().count, 6);
    assert.ok(db.prepare('PRAGMA table_info(users)').all().some((column) => column.name === 'active'));
    assert.equal(db.prepare('PRAGMA user_version').get().user_version, 0);
    assert.ok(db.prepare('SELECT password_hash FROM users WHERE username = \'admin\'').get().password_hash.startsWith('$argon2id$'));
    const dates = db.prepare('SELECT created_at FROM sales').all().map((row) => row.created_at);
    assert.ok(dates.every((date) => date >= Date.parse('2026-11-18T00:00:00.000Z') && date <= Date.parse('2026-12-18T12:00:00.000Z')));
    assert.equal(db.prepare('SELECT currency FROM settings WHERE id = 1').get().currency, 'PEN');
  } finally {
    db?.close();
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('no reemplaza una base existente sin la opción explícita', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({ now: new Date('2026-12-18T12:00:00.000Z'), days: 1, secondaryCount: 0 });
  try {
    await createSqliteSeed({ backup, output, secondaryCount: 0 });
    await assert.rejects(
      createSqliteSeed({ backup, output, secondaryCount: 0 }),
      /ya existe/
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});
