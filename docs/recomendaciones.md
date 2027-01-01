# Recomendaciones para el contrato Backup v3

## Contrato y conversión

- El formato emitido actualmente es `format_version: 3`. Las cantidades físicas viajan en milésimas y los campos use `_milesimas`; `codigo_barras` es independiente del SKU y puede ser `null`.
- Los respaldos v1/v2 solo se aceptan como importación explícita legacy. Sus unidades enteras se multiplican por 1.000 con comprobación de overflow y se validan los subtotales antes de deserializar o insertar.
- No se adivina la escala por el nombre de una columna. Una misma entidad con campos legacy y `_milesimas`, o con campos legacy en una versión v3, se rechaza.
- El redondeo half-up se aplica únicamente al subtotal monetario. No se redondean ni se convierten las cantidades físicas con pérdida. El total de venta debe coincidir con `suma(line_total_cents) + tax_cents - discount_cents`; los metadatos legacy sin esos ajustes se materializan a `0` antes de validar.
- En SQLite, los nombres físicos legacy de las columnas no cambian el contrato JSON. `schema_metadata` debe declarar `quantity_scale=3` y la base debe estar en el esquema v8 para evitar una segunda conversión.

## Restauración y operación offline

- La restauración debe ser transaccional: si un registro, subtotal, referencia o foreign key es inválido, no queda una mitad importada.
- Las cachés, páginas, mapas de IDs y colas se guardan por sucursal. Una operación conserva `branchId` desde el inicio de la petición; al reenviar se usa esa sucursal también en la cabecera `X-Branch-Id` y en los mapeos local→servidor.
- Si cambia el selector mientras una petición está pendiente, la respuesta, el fallback, la caché y la cola deben seguir usando la sucursal capturada, no la nueva.
- Los valores `null` de cachés parciales se conservan. Una caché ya normalizada no vuelve a multiplicarse; los campos ausentes no se interpretan como cantidades válidas.

## Verificación recomendada

Desde la raíz, ejecutar por separado:

```bash
node --test scripts/backup-contract.test.mjs scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs
node scripts/check-api-contract.mjs --self-test
node scripts/check-api-contract.mjs
npm --prefix apps/web run check
npm --prefix apps/web test -- --reporter=dot
```

Cuando esté disponible Rust stable/Cargo, añadir:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Las pruebas del workspace móvil se ejecutan desde `mobile/` con su propio toolchain. No se debe afirmar que el servidor Rust, Desktop o VXP-M están compilados hasta registrar esos resultados; las pruebas Node y Vitest no sustituyen esa validación.
