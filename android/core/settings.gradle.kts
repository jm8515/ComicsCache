// The app's plain-Kotlin core: the server API client, the local CBZ/CBR/EPUB/MOBI readers,
// offline downloads and the ComiDex theme tokens. It has no Android dependencies, so it builds
// and tests on any JVM: `gradle -p android/core test`.
pluginManagement {
    repositories {
        gradlePluginPortal()
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositories {
        mavenCentral()
    }
}

rootProject.name = "core"
