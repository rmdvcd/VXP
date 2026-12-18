# VXP — Especificación del proyecto

> **Estado:** propuesta v0.1 para revisión y aprobación.  
> **Fecha:** 2026-12-18.  
> **Alcance decidido:** MVP multiplataforma, sincronización únicamente por LAN y distribución local.

## 1. Metadatos

| Campo | Valor |
|---|---|
| Nombre del proyecto | **VXP** |
| Versión del documento | `0.1` (propuesta basada en el cuestionario `1.0`) |
| Fecha | `2026-12-18` |
| Autor / solicitante | Usuario del repositorio `rmdvcd/VXP`; nombre personal por confirmar |
| Prioridad | Por confirmar; el MVP incluye desktop, web, Android e iOS |
| Presupuesto máximo mensual | **0 USD/mes** para infraestructura y servicios |
| Distribución | Local; publicación en App Store/Google Play fuera del MVP |

## 2. Resumen y objetivos

| Pregunta | Respuesta |
|---|---|
| Descripción | Sistema portable de ventas e inventario con una aplicación principal de escritorio, vistas web secundarias y aplicaciones nativas para Android/iOS. |
| Problema | Centralizar productos, existencias, ventas, reportes y alertas sin depender de una base de datos en la nube. |
| Usuarios | Pequeños negocios, comerciantes y usuarios que necesitan control local de inventario. |
| Tipo | Mixta: escritorio + API/backend + web + aplicaciones móviles nativas. |
| Modelo | Proyecto de código abierto; licencia definitiva por confirmar. |

**Objetivos medibles propuestos:**

- Emparejar un dispositivo mediante QR y completar el primer acceso en menos de 5 minutos.
- Permitir altas, ediciones y bajas de productos, movimientos de stock y registro de ventas en todas las superficies.
- Generar reportes, alertas de stock bajo y exportaciones CSV/JSON.
- Sincronizar dispositivos únicamente cuando compartan la misma LAN, con control de versiones y detección de conflictos.
- Cumplir WCAG 2.2 AA en las interfaces web y nativas, con modo claro/oscuro y diseño responsive.
- Alcanzar una cobertura mínima del 70 % en la lógica crítica y en los flujos E2E seleccionados.

## 3. Tipos de usuario, roles y permisos

| Rol | Descripción | Permisos propuestos |
|---|---|---|
| Administrador | Gestiona la instalación y los usuarios. | Todos los permisos, usuarios, roles, dispositivos y configuración. |
| Gestor | Gestiona el catálogo, existencias y ventas. | Productos, stock, ventas, reportes, alertas y exportación. |
| Operador | Registra actividad comercial diaria. | Consultas autorizadas, ventas y movimientos de stock permitidos. |
| Lectura | Consulta información sin modificarla. | Solo lectura de los recursos permitidos. |

La autenticación será local, sin Supabase, Keycloak ni un servicio en la nube. Se propone autenticación por usuario/contraseña con hash Argon2id, sesiones con tokens aleatorios y autorización por rol. El QR se utilizará para emparejar dispositivos en LAN, no como sustituto de la autorización de cada usuario.

**Accesibilidad:** contraste mínimo WCAG 2.2 AA, navegación por teclado, etiquetas accesibles, foco visible, textos alternativos y respeto por `prefers-reduced-motion`.

## 4. UI, UX e IX

| Aspecto | Decisión |
|---|---|
| Sistema web | SvelteKit + TypeScript + Tailwind CSS + DaisyUI/componentes accesibles. |
| Sistema móvil | Jetpack Compose en Android y SwiftUI en iOS; la lógica compartida será Rust. |
| Diseño mobile-first/responsive | Sí; puntos de ruptura de referencia 320, 768, 1024 y 1440 px. |
| WCAG 2.2 AA | Sí. |
| Modo claro/oscuro | Sí, siguiendo la preferencia del sistema y con selector manual. |
| Idioma | Español en el MVP; la estructura podrá prepararse para i18n. |
| Onboarding | Guía de primer uso y emparejamiento QR en la misma LAN. |
| Retroalimentación | Notificaciones, estados de carga, esqueletos y confirmación de acciones destructivas. |
| Barras de desplazamiento | Estilos coherentes con el tema, sin ocultar contenido ni reducir la zona táctil. |
| Áreas seguras en móvil | El launcher y las barras del sistema no deben ocultar contenido; los colores se adaptarán al tema. |

## 5. Stack tecnológico propuesto

| Capa | Tecnología | Justificación |
|---|---|---|
| Núcleo compartido | Rust + UniFFI | Lógica de dominio y sincronización compilable para desktop, Android e iOS; UniFFI ofrece enlaces para Kotlin y Swift. |
| Desktop principal | Rust + Tauri | Binario nativo portable y interfaz web integrada. |
| Backend de escritorio | Rust + Axum | API HTTP local/LAN, autenticación, persistencia y sincronización. |
| Interfaz web | SvelteKit + TypeScript + Tailwind/DaisyUI | Vistas ligeras para navegador y compilación estática integrable en Tauri. |
| Base de datos | SQLite | Almacenamiento embebido, sin servicio externo ni coste mensual. |
| Android | Kotlin + Jetpack Compose + enlaces UniFFI | UI nativa y reutilización del núcleo Rust. |
| iOS | Swift + SwiftUI + enlaces UniFFI | UI nativa y reutilización del núcleo Rust. |
| Sitio promocional | SvelteKit con salida estática, HTML/CSS/JS y recursos optimizados | Parallax, diagramas, imágenes y demostraciones ligeras. |
| Alojamiento promocional | GitHub Pages o Cloudflare Pages | Opción estática gratuita; se confirmará el proveedor al desplegar. |
| Observabilidad | Logs estructurados con `tracing` + comprobaciones de salud | Sin infraestructura de pago. |
| IA/LLM | No aplica al MVP | No se requieren servicios de IA ni APIs de pago. |

Referencias de las herramientas: [Tauri](https://github.com/tauri-apps/tauri) y [UniFFI](https://github.com/mozilla/uniffi-rs).

## 6. Plataformas y compatibilidad

- **Desktop principal:** Windows, macOS y Linux mediante Tauri; compilaciones locales portables.
- **Web secundaria:** navegador de escritorio y móvil conectado a la aplicación desktop por LAN. No habrá instancias secundarias independientes del desktop.
- **Android:** compilación local con Kotlin; las versiones exactas se fijarán al configurar el proyecto.
- **iOS:** compilación local con Swift; las versiones exactas se fijarán al configurar el proyecto.
- **PWA:** no es un requisito del MVP; la web responsive sí lo es.
- **Sin relay ni VPS:** no se necesitará infraestructura remota para sincronizar.

## 7. Pruebas y calidad

| Nivel | Herramientas propuestas | Alcance |
|---|---|---|
| Unitarias Rust | `cargo test` | Dominio, validaciones, stock, ventas, roles y resolución de conflictos. |
| Integración | Rust + SQLite temporal y pruebas HTTP | Persistencia, API, autenticación y sincronización LAN. |
| Web | Vitest + Testing Library | Componentes, formularios y estados de la interfaz. |
| E2E web | Playwright | Inicio de sesión, productos, venta, stock, QR y sincronización crítica. |
| Móvil | Pruebas unitarias Kotlin/Swift y pruebas de enlaces | Contrato entre Rust y las plataformas nativas y flujos principales. |
| Accesibilidad | Verificación manual + automatización a11y en web | Contraste, teclado, foco y etiquetas. |

**Cobertura mínima propuesta:** 70 % en la lógica crítica; se medirá por capa y no se atribuirá una cobertura global ficticia.

## 8. Seguridad y cumplimiento

- Autenticación local con contraseñas hasheadas con Argon2id y sesiones con tokens aleatorios.
- Autorización por rol en backend; no se confiará únicamente en el cliente.
- Emparejamiento QR de dispositivos dentro de la misma LAN, con tokens de corta duración y revocación.
- Secretos mediante variables de entorno o almacenamiento seguro del SO; ningún secreto se incrustará en el código.
- TLS local/autofirmado o una política explícita de red de confianza será documentada antes de exponer la API; no se desplegará en Internet.
- SQLite con permisos de archivo y copias de seguridad locales. El cifrado avanzado en reposo queda como decisión posterior si se requieren datos sensibles.
- No se almacenarán datos personales en servicios externos. Si se incorporan datos de clientes o empleados, se revisará el RGPD antes de su uso.

## 9. Integraciones y flujos de datos

No hay integraciones externas obligatorias en el MVP.

**Flujo principal:**

1. El desktop abre SQLite y la API local/LAN.
2. El navegador secundario usa las vistas web de ese desktop.
3. Android/iOS se emparejan con QR y se conectan por LAN.
4. Las operaciones se validan en el núcleo Rust y se persisten con revisiones.
5. La sincronización intercambia cambios versionados; los conflictos se detectan y no se sobrescriben silenciosamente.
6. Las exportaciones se generan localmente en CSV/JSON.

## 10. Criterios de aceptación

- [ ] Compilan y pasan las pruebas de las capas implementadas.
- [ ] Existe un README con ejecución local y empaquetado; el despliegue del sitio estático usa solo servicios gratuitos.
- [ ] Existe documentación OpenAPI de la API y el README incluye las instrucciones de ejecución.
- [ ] Se implementan productos, stock, ventas, reportes, alertas y exportación.
- [ ] Desktop, web secundaria, Android e iOS comparten el núcleo Rust y el contrato de sincronización.
- [ ] La sincronización funciona únicamente en LAN; no se afirma compatibilidad con datos móviles/Internet.
- [ ] No hay credenciales hardcodeadas ni servicios de pago obligatorios.
- [ ] Hay logs estructurados y comprobaciones de salud.
- [ ] Se respetan WCAG 2.2 AA, temas claro/oscuro, diseño responsive y áreas seguras.
- [ ] El sitio promocional incluye parallax, diagramas/imágenes y demostraciones reales capturadas después de ejecutar la app.
- [ ] Existe `LICENSE` compatible con las dependencias elegidas.

## 11. Contexto adicional y resoluciones

- El desktop será la **única aplicación principal**; las secundarias son vistas web conectadas a ella.
- El emparejamiento móvil por QR y toda la sincronización requieren la misma LAN.
- La petición original de sincronización móvil por datos móviles/Internet queda **fuera de esta versión** por la decisión explícita de usar solo LAN y 0 USD/mes.
- No se usará un relay/VPS en esta versión.
- Las animaciones GIF reales se producirán cuando la aplicación esté ejecutable; no se presentarán maquetas como capturas reales.

## 12. Verificación de coste

| Recurso | Coste mensual previsto | Nota |
|---|---:|---|
| Rust, Tauri, SvelteKit, SQLite, UniFFI, Kotlin y Swift | 0 USD | Herramientas de código abierto; requieren SDKs locales. |
| Alojamiento del sitio promocional | 0 USD | GitHub Pages o Cloudflare Pages, sin backend de pago. |
| Relay/VPS/base de datos cloud | 0 USD | No se utilizan en esta versión. |
| IA, correo, pagos o monitorización remota | 0 USD | No aplica. |
| Logs y comprobaciones de salud | 0 USD | Locales. |
| Distribución local | 0 USD | No incluye publicación en tiendas. |

**Limitaciones de coste:** publicar en App Store/Google Play, firmar binarios o notarizar macOS puede exigir cuentas o certificados de pago. Esos cargos no están incluidos en el objetivo de 0 USD/mes y quedan fuera del MVP de distribución local.

## Pendientes antes de codificar

- Confirmar nombre del autor, prioridad y licencia definitiva.
- Aprobar esta propuesta y el plan de arquitectura.
- Confirmar la política concreta de TLS/certificados para la LAN.
