import fs from 'node:fs';

const escapeCommand = (value) => value
  .replaceAll('%', '%25')
  .replaceAll('\r', '%0D')
  .replaceAll('\n', '%0A');

function publish(level, title, path, { tail = false, chunkSize = 12_000 } = {}) {
  if (!fs.existsSync(path)) return;
  let text = fs.readFileSync(path, 'utf8');
  if (tail && text.length > chunkSize * 2) text = text.slice(-chunkSize * 2);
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

publish('error', 'Rust cargo check', 'artifacts/cargo-check.log', { tail: true });
publish('notice', 'Cargo.lock', 'Cargo.lock');
publish('notice', 'rustfmt patch', 'artifacts/rustfmt.patch');
