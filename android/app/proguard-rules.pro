# Reglas mínimas para conservar nombres JNI llamados desde Rust y C.
-keepclasseswithmembernames class com.sello.app.nativebridge.** {
    native <methods>;
}
-keep class com.sello.app.nativebridge.** { *; }
