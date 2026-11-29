import org.gradle.internal.os.OperatingSystem

plugins {
    id("fabric-loom") version "1.16-SNAPSHOT"
    id("org.jetbrains.kotlin.jvm") version "2.4.0"
    `maven-publish`
}

val mcVersion = property("minecraft_version") as String
group = "dev.harrison"
version = property("mod_version") as String
base { archivesName.set("panel-lib-gpui-mc$mcVersion") }

repositories {
    maven("https://maven.fabricmc.net/") { name = "Fabric" }
    mavenCentral()
}

dependencies {
    minecraft("com.mojang:minecraft:$mcVersion")
    mappings(loom.officialMojangMappings())
    modImplementation("net.fabricmc:fabric-loader:${property("fabric_loader")}")
    modImplementation("net.fabricmc.fabric-api:fabric-api:${property("fabric_api")}")
    modImplementation("net.fabricmc:fabric-language-kotlin:${property("flk")}")
    // MC-Inspector 0.1.2 + synthetic-input isolation (local build, feat/synthetic-input-isolation) (MCP host: screenshots + input injection) for autonomous in-game verification. Dev runtime only.
    // Loom does not load jar-in-jar mods from local files in dev, so MC-Inspector's nested jars (ImGui panel-lib
    // 0.1.5, imgui-java, rhino) are extracted into libs/nested and added directly.
    // Optional: only when the jars are present locally (fabric/libs is not committed).
    val inspector = file("libs/MC-Inspector-mc1.21.11-0.1.2.jar")
    if (inspector.exists()) {
        modLocalRuntime(files(inspector, "libs/nested/panel-lib-mc1.21.11-0.1.5.jar"))
        localRuntime(fileTree("libs/nested") { include("imgui-*.jar", "rhino-*.jar") })
    }
}

// ---- native host (Rust cdylib) -------------------------------------------------------------------
val nativeDir = rootProject.file("../native")
val nativeProfile = (findProperty("native_profile") as String?) ?: "release"
val os = OperatingSystem.current()
val arch = System.getProperty("os.arch").let { if (it == "aarch64" || it == "arm64") "aarch64" else "x86_64" }
val osTag = when { os.isMacOsX -> "macos"; os.isWindows -> "windows"; else -> "linux" }
val libName = when { os.isMacOsX -> "libpanel_host.dylib"; os.isWindows -> "panel_host.dll"; else -> "libpanel_host.so" }
val generatedNatives = layout.buildDirectory.dir("generated/natives")

val cargoBuild by tasks.registering(Exec::class) {
    group = "build"
    description = "Builds the panel_host native library with cargo."
    workingDir = nativeDir
    commandLine(listOfNotNull("cargo", "build", "-p", "panel_host", "--lib", if (nativeProfile == "release") "--release" else null))
    inputs.dir(nativeDir.resolve("crates"))
    inputs.dir(nativeDir.resolve("vendor/gpui/src/platform/embedded"))
    outputs.file(nativeDir.resolve("target/$nativeProfile/$libName"))
}

val copyNatives by tasks.registering(Copy::class) {
    dependsOn(cargoBuild)
    from(nativeDir.resolve("target/$nativeProfile/$libName"))
    into(generatedNatives.map { it.dir("natives/$osTag-$arch") })
}

sourceSets.main { resources.srcDir(generatedNatives) }
tasks.processResources {
    dependsOn(copyNatives)
    inputs.property("version", project.version)
    filesMatching("fabric.mod.json") { expand("version" to project.version) }
}

loom {
    runs {
        named("client") {
            client()
            configName = "Fabric Client ($mcVersion)"
            runDir("run")
            // Native hot reload: load the cargo output directly and reload it when it changes (see DevReload).
            vmArg("-Dpanellib.gpui.devNative=" + nativeDir.resolve("target/$nativeProfile/$libName").absolutePath)
            vmArg("-Dpanellib.gpui.demos=true")
        }
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_21
    targetCompatibility = JavaVersion.VERSION_21
    toolchain { languageVersion = JavaLanguageVersion.of(21) }
}
kotlin { jvmToolchain(21) }

// `./gradlew publishToMavenLocal` -> dev.harrison:panel-lib-gpui-mc<mc>:<version> (remapped jar with the native library for
// the building platform). Dependent mods: modImplementation + include.
publishing {
    publications {
        create<MavenPublication>("mod") {
            artifactId = "panel-lib-gpui-mc$mcVersion"
            from(components["java"])
        }
    }
}
