plugins {
    kotlin("jvm") version "2.4.21"
    kotlin("plugin.serialization") version "2.4.21"
    `java-library`
}

group = "app.comiccollect"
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
    // All Apache-2.0, except junrar (UnRAR licence: reads RAR, never writes it).
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    api("com.squareup.okhttp3:okhttp:4.12.1")
    implementation("com.github.junrar:junrar:8.1.2")

    testImplementation(kotlin("test"))
    testImplementation("com.squareup.okhttp3:mockwebserver:4.12.1")
}

tasks.test {
    useJUnitPlatform()
    // The theme test reads the design system's tokens.json from the main repo.
    systemProperty("comidex.tokens", rootDir.resolve("../../src/design-system/tokens.json").absolutePath)
}
