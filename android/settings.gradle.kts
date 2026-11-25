// The ComicCollect Android app. Build with ./gradlew assembleDebug from this folder.
// `core` is the app's pure-Kotlin heart (server client, readers, offline store), kept as its
// own build so its tests run on any JVM: ./gradlew -p core test
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "ComicCollect"
includeBuild("core")
include(":app")
