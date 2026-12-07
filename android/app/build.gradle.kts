import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    // Android Gradle plugin 9 compiles Kotlin itself, so org.jetbrains.kotlin.android isn't applied.
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "app.comicscache.android"
    // libarchive (the CBR reader) is built with this NDK and the CMake below. Both are ones
    // GitHub's Ubuntu runners have installed, so CI and code scanning don't download them.
    ndkVersion = "27.3.13750724"
    // Compose 1.13 (BOM 2026.11.01) needs the 37.1 minor SDK release to compile against.
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "app.comicscache.android"
        minSdk = 26
        targetSdk = 35
        // F-Droid reads these two lines to find the version, so keep them plain numbers and in step
        // with the version in Cargo.toml (1.2.3 -> versionCode 10203). The Android app workflow
        // checks that they agree. The release workflow also passes -PappVersionName and
        // -PappVersionCode, worked out the same way, which override them below.
        versionCode = 100
        versionName = "0.1.0"
        (findProperty("appVersionCode") as String?)?.let { versionCode = it.toInt() }
        (findProperty("appVersionName") as String?)?.let { versionName = it }

        externalNativeBuild {
            cmake {
                // The JNI layer is plain C, so no C++ runtime is bundled.
                arguments += listOf("-DANDROID_STL=none")
            }
        }
    }

    // Release signing, used only when the release workflow provides a keystore (docs/RELEASING.md).
    val keystore = System.getenv("ANDROID_KEYSTORE_FILE")
    if (keystore != null) {
        signingConfigs {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    // CBR (RAR) files are read by libarchive (BSD), built here from the source in
    // android/native/libarchive (a git submodule) for every phone ABI, with no prebuilt parts.
    // GitHub's code scanning checks out the repository without submodules and only reads the
    // Kotlin, so there (and only there) the C part is left out instead of failing the build.
    val libarchiveMissing = !file("../native/libarchive/CMakeLists.txt").exists()
    val codeScan = System.getenv("CODEQL_EXTRACTOR_JAVA_ROOT") != null || System.getenv("CODEQL_DIST") != null
    if (libarchiveMissing && codeScan) {
        logger.warn("libarchive submodule missing: building without the CBR reader for code scanning")
    } else {
        externalNativeBuild {
            cmake {
                path = file("../native/CMakeLists.txt")
                // Also preinstalled on GitHub's Ubuntu runners (like the NDK above).
                version = "3.31.5"
            }
        }
    }

    // Leave out the dependency list Android's build tools add to the APK's signing block. It's
    // encrypted with a Google key, so nobody else can read it, and F-Droid rejects APKs that carry it.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }

    packaging {
        resources {
            excludes += setOf(
                "META-INF/AL2.0", "META-INF/LGPL2.1", "META-INF/DEPENDENCIES", "META-INF/INDEX.LIST",
                "META-INF/versions/9/previous-compilation-data.bin", "META-INF/versions/9/OSGI-INF/MANIFEST.MF",
            )
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

/**
 * The app's colours come straight from the ComiDex design system: its tokens.json is copied into
 * the app's assets at build time and read when the app starts, so all eight themes match the
 * web and desktop apps without a second copy to keep in step.
 */
abstract class CopyComiDexTokens : DefaultTask() {
    @get:InputFile
    abstract val tokens: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val dir = outputDir.get().asFile.resolve("comidex")
        dir.mkdirs()
        tokens.get().asFile.copyTo(dir.resolve("tokens.json"), overwrite = true)
    }
}

val copyComiDexTokens = tasks.register<CopyComiDexTokens>("copyComiDexTokens") {
    tokens.set(rootProject.layout.projectDirectory.file("../src/design-system/tokens.json"))
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(copyComiDexTokens, CopyComiDexTokens::outputDir)
    }
}

dependencies {
    implementation("app.comicscache:core:1.0")

    implementation(platform("androidx.compose:compose-bom:2026.11.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.navigation:navigation-compose:2.10.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    implementation("androidx.datastore:datastore-preferences:1.3.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("io.coil-kt:coil-compose:2.7.0")
}
