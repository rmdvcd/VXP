# Reglas ProGuard / R8 para UniFFI (cu.vxpm.core) y JNA (FFI-06, DIS-02).
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { *; }
-dontwarn com.sun.jna.**
-dontwarn java.awt.**

-keep class cu.vxpm.core.** { *; }
-keepclassmembers class cu.vxpm.core.** { *; }
-keep class cu.vxpm.android.datos.** { *; }
