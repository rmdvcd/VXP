# VXP iOS

Proyecto SwiftUI generado con [XcodeGen](https://github.com/yonaskolb/XcodeGen).

```sh
# Una vez instalados Rust, cargo-ndk y XcodeGen:
../../scripts/build-mobile-rust.sh
xcodegen generate
open Vxp.xcodeproj
```

Antes de compilar para dispositivo o simulador iOS:

1. Genera los bindings Swift con el script anterior.
2. Compila `vxp-core` para `aarch64-apple-ios` y `aarch64-apple-ios-sim`.
3. Añade la biblioteca resulting y el módulo `VxpCore` al target desde la configuración de build del proyecto.
4. Configura la dirección LAN y un token de sesión/dispositivo en la pantalla.

La interfaz respeta el tema del sistema y los insets de seguridad de SwiftUI. No se incluye firma de distribución ni publicación en App Store en el MVP local.
