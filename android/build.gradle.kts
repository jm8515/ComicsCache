plugins {
    // Kotlin stays on 2.4.x until GitHub's code scanning (CodeQL) can read Kotlin 2.5 (github/codeql#23167);
    // with 2.5 the Android code scan fails. Dependabot skips 2.5 for the same reason (.github/dependabot.yml).
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
