# VXP-M

VXP-M es la extensión móvil de VXP para Android e iOS. Este directorio es un
workspace independiente: no forma parte del workspace Rust de la raíz y no
sustituye las aplicaciones web ni el envoltorio Desktop multiplataforma de VXP.

Para Windows con Docker Desktop y emulador Android, consulta la
[guía de desarrollo Windows](../docs/DESARROLLO-WINDOWS.md). La guía separa las
pruebas estáticas, la API demo en contenedores y las validaciones nativas que
aún requieren ejecución en el host.

## Alcance

Incluye:

- `android/`: aplicación Kotlin/Compose, recursos, ProGuard y configuración Gradle.
- `ios/`: aplicación SwiftUI, paquete `VXPMKit`, pruebas y especificación XcodeGen.
- `rust/crates/vxpm-*`: los crates necesarios por la fachada UniFFI heredada.
- `shared/`: catálogos canónicos de i18n, tokens e iconos.
- `generated/`: recursos derivados de esos catálogos; no se editan a mano.

No se importaron Web-Desktop, Tauri, CLI, el puente PWA/WASM, el servicio relay
ni assets ajenos. Los tipos y campos relay heredados se conservan por compatibilidad, pero
no abren conexiones ni persisten configuraciones relay: el transporte está
deshabilitado y solo se admiten Wi-Fi/LAN y hotspot. No se publicaron APK, IPA,
XCFramework ni archivos de firma.

## Arquitectura y brecha con VXP

La arquitectura actual conserva la frontera de la interfaz:

```text
Android (Kotlin) / iOS (Swift)
                  |
                  v
        vxpm-ffi (UniFFI, DTO estables)
                  |
                  v
       vxpm-core ───────→ vxp-contracts
       (roles y         (Permission, Capability
        defaults)         y Role compartidos)
                  |
                  v
       vxpm-domain y crates heredados
```

`vxpm-core` depende por ruta de `crates/vxp-contracts`. `PermisoOperativo` es un
alias de `vxp_contracts::Permission`, no una segunda enumeración: los códigos
canónicos se comparten y los alias legacy se normalizan en un adaptador móvil
explícito, sin ampliar el parser del servidor. Los
defaults de `Principal` y `Secundaria` derivan de `vxp_contracts::Role` (`Jefe` y
`Manager`, respectivamente), sin convertir los overrides explícitos en permisos
heredados ni permitir un bypass por rol. `Principal` y `Secundaria` son roles de
dispositivo, no la cuenta técnica Admin del servidor. La fachada heredada autoriza
las operaciones de administración local del dueño por `Rol::Principal`, sin
inyectar `administration` al derivar el rol comercial `Jefe`. El wrapper
administrativo también respeta un override vacío, pero no exige el umbrella para
el dueño. Los overrides explícitos de una Secundaria no conceden una sesión Admin
al servidor ni permiten crear/editar locales, licencias, respaldos o la
configuración global de sincronización. La re-vinculación local tampoco permite
a una Secundaria autoascenderse a Principal ni cambiar su `local_asignado`;
la reasignación posterior corresponde al Principal. La auditoría y las lecturas/ciclos de
sincronización admitidos conservan el `local_asignado`; `sincronizar_ahora` es una
operación de Secundaria y `configurar_sync` es exclusiva de Principal. La
equivalencia granular con las capacidades nativas queda pendiente de validación
nativa.

Esta es una equivalencia real del contrato de autorización, no una afirmación de
que todos los modelos comerciales sean idénticos. `vxpm-domain` todavía conserva
sus modelos de producto, venta, turnos, stock decimal y persistencia; `vxp-core`
tiene revisiones y stock entero. No se inventó una conversión lossy ni una
migración automática de bases `.vxpm`/SQLite. La equivalencia completa de esos
modelos requiere adaptadores checked, reglas de migración y pruebas de
round-trip antes de cambiar la fachada o los DTO nativos.

## Conexión con el servidor Desktop

Desktop de Windows y Linux es el **launcher del servidor del sistema**. La
primaria abre SQLite y expone la API completa y la PWA; la secundaria se conecta
a esa primaria y proxifica las peticiones sin crear SQLite local. El contrato
objetivo para VXP-M es configurar la URL HTTP/HTTPS del servidor primario (o de
una secundaria autorizada), no una instancia aislada de administración. Las
rutas de productos, ventas, reportes, auditoría y respaldos siguen el mismo
contrato de permisos que la PWA.

**Estado actual de Android:** la aplicación no tiene permiso INTERNET en el
manifest y `ComposeUiYA11yTest` lo exige, porque está pensada como offline.
Además, `RepositorioNucleoFfi` usa el núcleo local VXP-M y todavía no existe un
adaptador HTTP que traduzca esas operaciones al servidor VXP. Por tanto, la URL
no está disponible para configurar en la app actual y no se puede conectar al
API de Docker Desktop; esto queda `PENDIENTE`, no validado. El transporte relay
heredado sigue deshabilitado y no se debe configurar para esta conexión. La
validación del adaptador nativo y de las apps móviles en dispositivo requiere
una ejecución en hosts Android/iOS.

## Identidades

- Nombre visible: **VXP-M**.
- Identificadores técnicos: `VXPM`, `vxpm` y paquetes `cu.vxpm.*`.
- Librerías: `VXPMKit`, `VXPMCore`, `VXPMError` y `AppVXPM`.
- Respaldo: extensión `.vxpm`.
- Icono de aplicación: la ilustración importada de teléfono e inventario se
  conserva en las densidades, el launcher redondo y el monocromo de Android; iOS
  usa la misma ilustración en `AppIcon-1024.png` con fondo blanco opaco para el
  catálogo de iconos.

Los prefijos estables de errores y protocolos heredados se conservaron para no
cambiar accidentalemente contratos de compatibilidad.

## Licencia y procedencia

El workspace móvil declara `license = "PROPRIETARY"`. El código de origen se incorporó
con autorización del dueño para esta migración; esa autorización no equivale a validar
una relicenciación MIT ni autoriza una redistribución abierta adicional. La procedencia
verificada es el commit `bdb04806689961e63b175bf76d75bcfcdd176cbe`. Consulta
[`LICENCIA.md`](LICENCIA.md) antes de publicar o distribuir el código.

## Generación de recursos

Desde `mobile/`:

```bash
python3 tools/regenerar_movil.py
python3 tools/regenerar_movil.py --verificar
python3 -m unittest discover -s tools -p 'test_*.py' -v
python3 tools/verificar_textos.py
python3 tools/verificar_arquitectura.py
```

`regenerar_movil.py` genera i18n, tokens e iconos en `generated/` y sincroniza
las copias consumidas por iOS. El modo `--verificar` no escribe archivos.

## Compilación nativa

Los bindings UniFFI y los XCFramework no están versionados. Se generan con Rust
y las herramientas de cada plataforma; no se crearon binarios a mano.

```bash
cd mobile
cargo test --workspace --locked
bash tools/generar_bindings_ffi.sh
```

Android requiere JDK 17, Android NDK, `cargo-ndk` y OpenSSL estático para las
ABIs configuradas. El wrapper usa Gradle 8.11.1; los scripts generan `jniLibs` y
Kotlin en `android/app/src/main/java`. En Windows se invoca `gradlew.bat` desde
`android/`; los scripts Bash y de OpenSSL se preparan desde WSL2 Ubuntu como
indica la [guía de Windows](../docs/DESARROLLO-WINDOWS.md). Después se pueden
ejecutar las pruebas JVM y `assembleDebug`. El emulador x86_64 se crea con
Android Studio; la app actual es offline y no se presenta como conectada al API.
No se ejecuta release ni se publica un artefacto.

iOS requiere macOS, Xcode 16, Swift 5.10, XcodeGen y los targets Rust de dispositivo
y simulador. `construir_xcframework_ios.sh` genera `VXPMFFI.xcframework`; se copian
sus bindings a `ios/Generated/` antes de `xcodegen generate --spec ios/project.yml`.
Las pruebas Swift y XCTest deben ejecutarse en un host con toolchain Apple.

## Nota de migración `.vxpm`

La extensión `.vxpm` es un **cambio incompatible** con los respaldos anteriores.
No se implementó un conversor automático ni se validó una migración de archivos.
Antes de actualizar, conserva una copia del respaldo original. Después, exporta o
importa mediante el flujo cifrado de VXP-M y comprueba la integridad; cambiar
solamente el sufijo del archivo no es una migración segura. Esta operación queda
pendiente de validación en dispositivo.

## Evidencia y pendientes

Verificado aquí: generación y sincronización de recursos, pruebas de Python,
verificador estático, grep de identificadores antiguos, lectura de JSON/TOML/YAML
y comprobación estructural del grafo y del wrapper Gradle. La última pasada obtuvo
trece pruebas Python y el verificador de arquitectura OK. El verificador ignora
los artefactos locales ignorados por Git para que Android Studio/Gradle no generen
falsos fallos en esa auditoría.

Pendiente en CI o en hosts nativos: la resolución y compilación de Cargo con
`--locked`, bindings UniFFI, Gradle, Kotlin, Swift, XCFramework, XCTest y pruebas
en dispositivo. En el sandbox se consiguió una toolchain temporal y
`cargo metadata --no-deps --offline` reconoció los nueve paquetes del workspace,
pero Cargo no pudo descargar dependencias por el fallo TLS de `index.crates.io`;
por tanto, el parseo Rust no equivale a compilación o pruebas. El lock conserva
dependencias opcionales de otras plataformas que Cargo registra, pero no importa
ni habilita una aplicación PWA. La sincronización heredada también requiere
revisar permisos de red y su política; no se habilitó un servicio relay.
