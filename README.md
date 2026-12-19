# VXP

Sistema portable de ventas e inventario, con escritorio Rust como aplicación principal, vistas web secundarias y aplicaciones Android/iOS separadas.

## Estado de la implementación

> **MVP parcial:** el repositorio contiene la vista web y una API de demostración en memoria, además del núcleo Rust, el servidor Axum/SQLite y el desktop Tauri como código fuente. La base registra evidencia de compilación y ejecución de desktop y Android en `AGENTE.md` y `capturas/README.md`. Android incluye bindings y librerías en el árbol; iOS conserva sus scaffolds Swift/UniFFI y sigue pendiente de compilación y tests para dispositivo o simulador.

La sincronización del MVP está limitada a **LAN**. No se incluye relay/VPS ni se afirma soporte para sincronización por datos móviles/Internet.

## Vista previa web local

Requiere Node.js 22 o superior.

```bash
npm --prefix apps/web install
node scripts/dev-api.mjs
# En otra terminal:
npm --prefix apps/web run dev -- --port 5173
```

`scripts/dev-api.mjs` es **solo una API de demostración en memoria**: sus datos se reinician al detener el proceso. La aplicación de producción debe usar `crates/vxp-server` y SQLite.

La vista incluye acceso/configuración, resumen, productos e inventario, ventas con descuento de stock, reportes, alertas de stock bajo, emparejamiento QR, ajustes y sitio promocional. Reportes permite descargar productos y ventas en CSV y JSON.

## Verificación web

```bash
make web-check
# o, por separado:
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
```

Las pruebas de cobertura miden `src/lib/api.ts` y `src/lib/format.ts` con un umbral mínimo del 70 %. Las pruebas E2E de Playwright cubren el flujo crítico de producto, venta, reportes y descargas:

```bash
npm --prefix apps/web run test:e2e
```

Playwright usa el Chromium instalado habitualmente. En entornos sin descarga de navegador se puede indicar un ejecutable compatible con `VXP_CHROMIUM_PATH`.

## Contrato de API

- Documento OpenAPI 3.1: `packages/api/openapi.json`.
- Comprobación de rutas entre Axum y OpenAPI: `make api-check`.
- Exportaciones: `/api/export/products.csv`, `/api/export/sales.csv`, `/api/export/products.json` y `/api/export/sales.json`.

## Compilación y evidencia nativa

Con Rust, Cargo y los SDK correspondientes instalados:

```bash
make rust-check
make rust-test
make mobile-bindings
```

La base documenta builds del workspace Rust, Tauri (MSI/NSIS) y Android debug APK, además de capturas y GIF reales de desktop y Android. Las evidencias y sus límites están registrados en `AGENTE.md` y `capturas/README.md`; esta PR no ejecuta esos builds nativos. iOS sigue pendiente de compilación y de tests mediante GitHub Actions/Appetize. Los GIF se capturan únicamente después de ejecutar la aplicación y no se presentan como demostraciones simuladas.

## Documentación

- [Especificación del proyecto](docs/Especificacion-proyecto.md)
- [Plan de arquitectura](docs/ARQUITECTURA.md)
- [Guía para agente en Windows 11, Docker Desktop y Android](AGENTE.md)
- [Capturas y evidencia](capturas/README.md)
- [Identidad visual de VXP](packages/design/README.md)

Los documentos de `docs/` describen la propuesta y sus decisiones; este README indica el estado real de la implementación.
