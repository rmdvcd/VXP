import fs from 'node:fs';
import zlib from 'node:zlib';

const escapeCommand = (value) => value
  .replaceAll('%', '%25')
  .replaceAll('\r', '%0D')
  .replaceAll('\n', '%0A');

function publishText(level, title, text, { tail = false, chunkSize = 4_000 } = {}) {
  if (tail && text.length > 12_000) text = text.slice(-12_000);
  const characters = Array.from(text);
  const chunks = [];
  for (let index = 0; index < characters.length; index += chunkSize) {
    chunks.push(characters.slice(index, index + chunkSize).join(''));
  }
  if (!chunks.length) chunks.push('(archivo vacío)');
  chunks.forEach((chunk, index) => {
    const part = String(index + 1).padStart(2, '0');
    console.log(`::${level} title=${title} ${part}/${String(chunks.length).padStart(2, '0')}::${escapeCommand(chunk)}`);
  });
}

function publish(level, title, path, options = {}) {
  if (fs.existsSync(path)) publishText(level, title, fs.readFileSync(path, 'utf8'), options);
}

publish('error', 'Rust cargo check', 'artifacts/cargo-check.log', { tail: true });
const files = {
  lockfile: fs.existsSync('Cargo.lock') ? fs.readFileSync('Cargo.lock', 'utf8') : null,
  rustfmt: fs.existsSync('artifacts/rustfmt.patch') ? fs.readFileSync('artifacts/rustfmt.patch', 'utf8') : '',
};
const compressed = zlib.gzipSync(JSON.stringify(files), { level: 9 }).toString('base64');
publishText('notice', 'VXP files.gz.b64', compressed);
