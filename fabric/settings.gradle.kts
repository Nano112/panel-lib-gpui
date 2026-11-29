pluginManagement {
    repositories {
        maven("https://maven.fabricmc.net/") { name = "Fabric" }
        maven("https://maven.kikugie.dev/releases") { name = "KikuGie Releases" }
        maven("https://maven.kikugie.dev/snapshots") { name = "KikuGie Snapshots" }
        mavenCentral()
        gradlePluginPortal()
    }
}

plugins {
    id("dev.kikugie.stonecutter") version "0.9.5"
}

rootProject.name = "panel-lib-gpui"

// One subproject per Minecraft version (versions/<mc>/). Sources are kept in 1.21.11 form; Stonecutter comments
// switch the version-specific blocks. Per-version pins live in versions/<mc>/gradle.properties.
stonecutter {
    create(rootProject) {
        versions("1.21.8", "1.21.9", "1.21.10", "1.21.11", "26.1", "26.2", "26.3")
        vcsVersion = "1.21.11"
    }
}
