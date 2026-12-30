// Root project: plugin versions only. The Android application plugin (AGP 9.x)
// supplies the built-in Kotlin Android plugin; only the Compose compiler
// plugin is applied in the app module. See docs/adr/0105-*.md.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
