plugins {
    // Kotlin 2.4.x until CodeQL reads Kotlin 2.5; see the note in ../build.gradle.kts.
    kotlin("jvm") version "2.4.21"
    kotlin("plugin.serialization") version "2.4.21"
    `java-library`
}

group = "app.comicscache"
version = "1.0"

// Java 17 bytecode, which Android's build tools accept; any newer JDK can build it.
java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    // All Apache-2.0. CBR files are read by libarchive (BSD), built from source; see below.
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    api("com.squareup.okhttp3:okhttp:4.12.1")

    testImplementation(kotlin("test"))
    testImplementation("com.squareup.okhttp3:mockwebserver:4.12.1")
}

/*
 * CBR files are read by libarchive through a small JNI library (android/native). The app builds it
 * for phones with the Android NDK; for these tests it's built for this computer with CMake and a C
 * compiler (cmake, plus gcc/clang or Visual Studio, must be installed) from the same source.
 */
val nativeSource = rootDir.resolve("../native")
val nativeBuild = layout.buildDirectory.dir("native")

val configureNative = tasks.register<Exec>("configureNative") {
    description = "Configures the libarchive JNI library for this computer."
    inputs.file(nativeSource.resolve("CMakeLists.txt"))
    outputs.file(nativeBuild.map { it.file("CMakeCache.txt") })
    val buildDir = nativeBuild.get().asFile
    commandLine(
        "cmake", "-S", nativeSource.absolutePath, "-B", buildDir.absolutePath,
        "-DCMAKE_BUILD_TYPE=Release", "-DJNI_HOME=${System.getProperty("java.home")}",
    )
}

val buildNative = tasks.register<Exec>("buildNative") {
    description = "Builds the libarchive JNI library for this computer, for the tests."
    dependsOn(configureNative)
    inputs.files(fileTree(nativeSource) { include("*.c", "CMakeLists.txt", "libarchive/libarchive/*.c", "libarchive/libarchive/*.h") })
    outputs.dir(nativeBuild.map { it.dir("lib") })
    commandLine(
        "cmake", "--build", nativeBuild.get().asFile.absolutePath, "--config", "Release",
        "--target", "comicscache_archive", "--parallel",
    )
}

tasks.test {
    useJUnitPlatform()
    dependsOn(buildNative)
    systemProperty("java.library.path", nativeBuild.get().dir("lib").asFile.absolutePath)
    // libarchive's own RAR test files (real RAR 4 and RAR 5 archives) are reused by RarTest.
    systemProperty("libarchive.tests", nativeSource.resolve("libarchive/libarchive/test").absolutePath)
    // The theme test reads the design system's tokens.json from the main repo.
    systemProperty("comidex.tokens", rootDir.resolve("../../src/design-system/tokens.json").absolutePath)
}
