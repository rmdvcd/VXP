# VXP — Plan de arquitectura

> Documento de diseño asociado a `Especificacion-proyecto.md`. Estado: propuesta v0.1.

## 1. Decisiones vinculantes

1. La aplicación de escritorio es la aplicación principal y contiene el backend Rust y SQLite.
2. Las vistas secundarias son páginas web servidas por ese escritorio y accesibles por LAN.
3. Android e iOS son aplicaciones nativas separadas, con interfaz Kotlin/Swift y enlaces generados del núcleo Rust.
4. El núcleo de dominio y sincronización se compila para escritorio, Android e iOS mediante UniFFI.
5. Toda la sincronización y el emparejamiento QR son locales a la misma LAN.
6. No hay relay, VPS, base de datos en la nube ni dependencia de Internet para el MVP.
7. La distribución es local; las tiendas, la firma y la notarización no forman parte del MVP.
8. El sitio promocional es estático, ligero y visual; sus GIF reales se capturan al final.

## 2. Diagrama de contexto

```text
                    [ VXP Desktop principal ]
              Tauri + núcleo Rust + Axum + SQLite
                          |
                  HTTP/JSON por LAN
          /               |               \
         /                |                \
[ Navegador secundario ] [ Android Kotlin ] [ iOS Swift ]
 SvelteKit + Tailwind     Compose + UniFFI    SwiftUI + UniFFI
         \                |                /
          \               |               /
           \---- QR de emparejamiento y tokens ----
                    Todos en la misma LAN

[Sitio promocional estático] -> GitHub Pages / Cloudflare Pages
Parallax, diagramas, imágenes y GIF reales una vez ejecutable la app.
```

El navegador no ejecuta una segunda instancia independiente de VXP: consume la API y las vistas del escritorio principal.

## 3. Capas y responsabilidades

### `vxp-core`

Rust, sin dependencias de Tauri, Axum ni de las interfaces nativas.

- Modelos de producto, categoría, stock, venta, usuario, rol y dispositivo.
- Reglas de validación y cálculo de existencias.
- Generación de identificadores y revisiones de registros.
- Cola de operaciones y resolución de conflictos.
- Interfaz UniFFI para Kotlin y Swift.

### `vxp-server`

Rust + Axum + SQLite en el escritorio.

- API REST/JSON y OpenAPI.
- Autenticación, sesiones, roles y emparejamiento de dispositivos.
- Persistencia transaccional con SQLite.
- Logs estructurados y `/healthz`.
- Sirve la compilación web estática de SvelteKit.

### `vxp-desktop`

Tauri + Rust.

- Ventana principal, ciclo de vida, almacenamiento local y arranque del servidor.
- Integración de la interfaz web empaquetada.
- Configuración portable y manejo de errores del sistema operativo.

### `apps/web`

SvelteKit + TypeScript + Tailwind/DaisyUI.

- Vistas de productos, stock, ventas, reportes y administración.
- Componentes accesibles, temas claro/oscuro y diseño responsive.
- Compilación estática para Tauri y páginas promocionales.

### `apps/android`

Kotlin + Jetpack Compose.

- Interfaz nativa, áreas seguras y contraste por tema.
- Consumo de los enlaces UniFFI del núcleo Rust.
- Adaptadores nativos para red, almacenamiento y ciclo de vida.

### `apps/ios`

Swift + SwiftUI.

- Interfaz nativa, áreas seguras y contraste por tema.
- Consumo de los enlaces UniFFI del núcleo Rust.
- Adaptadores nativos para red, almacenamiento y ciclo de vida.

## 4. Estructura de carpetas propuesta

```text
.
├── README.md
├── LICENSE
├── Makefile
├── docker-compose.yml              # opcional para vista previa web local
├── Cargo.toml                      # espacio de trabajo Rust
├── crates/
│   ├── vxp-core/
│   ├── vxp-server/
│   └── vxp-desktop/
├── apps/
│   ├── web/
│   ├── android/
│   └── ios/
├── packages/
│   ├── api/                        # OpenAPI y contratos compartidos
│   └── design/                     # tokens y componentes de referencia
├── docs/
│   ├── Especificacion-proyecto.md
│   └── ARQUITECTURA.md
└── scripts/
    ├── build-mobile-rust.sh
    └── capture-demo.sh
```

## 5. Integración del núcleo Rust con móvil

```text
[Núcleo Rust independiente de la interfaz]
        |
        +-- UniFFI -> enlaces Kotlin -> Android/Compose
        +-- UniFFI -> enlaces Swift  -> iOS/SwiftUI

Escritorio: llamadas directas al mismo crate Rust.
Móvil: adaptadores nativos para SQLite/red; el dominio y las
       reglas de sincronización permanecen en Rust.
```

Los adaptadores nativos no duplicarán las reglas de negocio. Las pruebas de contrato verificarán que escritorio y móvil produzcan los mismos resultados para las mismas operaciones.

## 6. Modelo de sincronización LAN

- El escritorio es la fuente autoritativa durante el MVP.
- Cada registro tiene identificador, revisión y marca de tiempo de modificación.
- Los dispositivos envían operaciones con la revisión conocida.
- Si la revisión no coincide, el servidor devuelve un conflicto y el cliente debe resolverlo o mostrar el conflicto al usuario.
- Las operaciones sin conexión se encolan localmente y se envían al volver a estar en LAN.
- El QR contiene una URL temporal de emparejamiento y la huella digital del dispositivo; no contiene contraseñas ni datos de negocio.
- No se enviará información a Internet ni a un relay.

## 7. API, errores y observabilidad

- OpenAPI generado desde las rutas Rust; documentación publicada en `docs/api`.
- Respuestas de error tipadas: validación, autenticación, autorización, conflicto, no encontrado y error interno.
- Logs estructurados con ID de correlación, sin registrar contraseñas, tokens ni datos sensibles.
- Comprobaciones de salud de aplicación, base de datos y estado del servidor LAN.
- Los tiempos de respuesta y errores se registrarán sin datos personales.

## 8. Sitio promocional

- SvelteKit con salida estática y animaciones CSS/JS que respeten `prefers-reduced-motion`.
- Parallax de desplazamiento ligero y accesible.
- Diagramas de arquitectura y capturas/imágenes promocionales optimizadas.
- GIF o video real capturado de la aplicación terminada; etiquetado como demostración real.
- Sin rastreadores ni servicios de analítica de pago.

## 9. Fases de implementación

1. Espacio de trabajo Rust, núcleo de dominio, SQLite y pruebas unitarias.
2. API Axum, autenticación/roles, comprobaciones de salud y OpenAPI.
3. Tauri y interfaz web SvelteKit para escritorio y vistas secundarias.
4. Compilaciones Rust/UniFFI y apps nativas Kotlin/Swift.
5. Sincronización LAN, QR, cola sin conexión y conflictos.
6. Sitio promocional, capturas reales y documentación final.
7. Suite completa, cobertura crítica, revisión de accesibilidad y empaquetado local.

## 10. Restricciones de coste y alcance

| Restricción | Resolución |
|---|---|
| 0 USD/mes | SQLite, herramientas de código abierto, logs locales y alojamiento estático gratuito. |
| Sin relay | Sincronización exclusivamente LAN; Internet/datos móviles excluidos. |
| Núcleo Rust en móvil | UniFFI + adaptadores nativos; compilaciones locales. |
| Distribución local | No incluye App Store, Google Play, firma ni notarización. |
| GIF reales | Se generan después de ejecutar la aplicación, no antes. |

Este documento no afirma que la implementación exista todavía: describe la solución propuesta y sus límites.
