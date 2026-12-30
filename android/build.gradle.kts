// Configuración raíz del proyecto Android usando AGP 9.5.3 (Kotlin integrado)
// y el plugin del compilador Compose para Kotlin 2.5.0.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
