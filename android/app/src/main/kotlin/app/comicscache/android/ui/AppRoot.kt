package app.comicscache.android.ui

import android.app.Activity
import android.net.Uri
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import app.comicscache.core.theme.ComiDexTokens
import app.comicscache.android.AppGraph
import app.comicscache.android.Connection
import app.comicscache.android.ui.common.AppIcons
import app.comicscache.android.ui.common.LocalConnection
import app.comicscache.android.ui.lists.ArcScreen
import app.comicscache.android.ui.lists.CollectionScreen
import app.comicscache.android.ui.lists.ListsScreen
import app.comicscache.android.ui.lists.ReadListScreen
import app.comicscache.android.ui.manage.AccountScreen
import app.comicscache.android.ui.manage.ApiKeysScreen
import app.comicscache.android.ui.manage.ClientsScreen
import app.comicscache.android.ui.manage.HistoryScreen
import app.comicscache.android.ui.manage.IndexersScreen
import app.comicscache.android.ui.manage.JobsScreen
import app.comicscache.android.ui.manage.LibrariesScreen
import app.comicscache.android.ui.manage.LogsScreen
import app.comicscache.android.ui.manage.MaintenanceScreen
import app.comicscache.android.ui.manage.ManageScreen
import app.comicscache.android.ui.manage.NotificationsScreen
import app.comicscache.android.ui.manage.PullListScreen
import app.comicscache.android.ui.manage.SettingsGroupScreen
import app.comicscache.android.ui.manage.SettingsScreen
import app.comicscache.android.ui.manage.TrashScreen
import app.comicscache.android.ui.manage.UsersScreen
import app.comicscache.android.ui.manage.WantedScreen
import app.comicscache.android.ui.phone.PhoneScreen
import app.comicscache.android.ui.reader.ReaderScreen
import app.comicscache.android.ui.reader.ReadSource
import app.comicscache.android.ui.theme.ComicsCacheTheme
import app.comicscache.android.ui.theme.parseRadii

/** Moving between screens. */
class Nav(val controller: NavHostController) {
    fun go(route: String) = controller.navigate(route) { launchSingleTop = true }
    fun back() {
        controller.popBackStack()
    }
    fun series(id: Long) = go("series/$id")
    fun book(id: Long) = go("book/$id")
    fun read(source: ReadSource, key: String) = go("read/${source.name.lowercase()}/${Uri.encode(key)}")

    /** Opens the next book in place of the current reader, so Back returns to where reading began. */
    fun readInstead(source: ReadSource, key: String) {
        controller.popBackStack()
        read(source, key)
    }
}

val LocalNav = staticCompositionLocalOf<Nav> { error("No navigation") }

@Composable
fun AppRoot(graph: AppGraph) {
    val themeId by graph.session.theme.collectAsStateWithLifecycle("system")
    val systemDark = isSystemInDarkTheme()
    val wanted = if (themeId == "system") (if (systemDark) "dark" else "light") else ComiDexTokens.RENAMED[themeId] ?: themeId
    val theme = graph.themes.firstOrNull { it.id == wanted } ?: graph.themes.first()
    val radii = remember { parseRadii(graph.tokensJson) }

    val view = LocalView.current
    if (!view.isInEditMode) {
        SideEffect {
            val window = (view.context as Activity).window
            WindowCompat.getInsetsController(window, view).apply {
                isAppearanceLightStatusBars = !theme.isDark
                isAppearanceLightNavigationBars = !theme.isDark
            }
        }
    }

    ComicsCacheTheme(theme, radii) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            val started by graph.started.collectAsStateWithLifecycle()
            val connection by graph.connection.collectAsStateWithLifecycle()
            val c = connection
            when {
                !started -> Box(Modifier.fillMaxSize())
                c == null -> SignedOutApp(graph)
                else -> CompositionLocalProvider(LocalConnection provides c) { SignedInApp(graph, c) }
            }
        }
    }
}

private data class Tab(val route: String, val label: String, val icon: ImageVector)

@Composable
private fun SignedInApp(graph: AppGraph, c: Connection) {
    val controller = rememberNavController()
    val nav = remember(controller) { Nav(controller) }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(Unit) { graph.messages.collect { snackbar.showSnackbar(it) } }
    // Send reading done offline as soon as the app starts with a connection.
    LaunchedEffect(c) { graph.syncOfflineProgress(c) }
    OpenPendingFile(graph, nav)

    val tabs = listOf(
        Tab("home", "Home", Icons.Default.Home),
        Tab("library", "Library", AppIcons.Library),
        Tab("lists", "Lists", AppIcons.Bookmarks),
        Tab("phone", "On phone", AppIcons.Phone),
        Tab("manage", if (c.account.isAdmin) "Manage" else "Account", Icons.Default.Settings),
    )
    val entry by controller.currentBackStackEntryAsState()
    val route = entry?.destination?.route
    val showTabs = tabs.any { it.route == route }

    CompositionLocalProvider(LocalNav provides nav) {
        Scaffold(
            contentWindowInsets = WindowInsets(0),
            snackbarHost = { SnackbarHost(snackbar) },
            bottomBar = {
                if (showTabs) {
                    NavigationBar(containerColor = MaterialTheme.colorScheme.surfaceContainer) {
                        for (t in tabs) {
                            NavigationBarItem(
                                selected = route == t.route,
                                onClick = {
                                    controller.navigate(t.route) {
                                        popUpTo("home") { saveState = true }
                                        launchSingleTop = true
                                        restoreState = true
                                    }
                                },
                                icon = { Icon(t.icon, contentDescription = null) },
                                label = { Text(t.label) },
                            )
                        }
                    }
                }
            },
        ) { padding ->
            NavHost(controller, startDestination = "home", modifier = Modifier.padding(padding).consumeWindowInsets(padding)) {
                composable("home") { HomeScreen() }
                composable("search") { SearchScreen() }
                composable("library") { LibraryScreen() }
                composable("lists") { ListsScreen() }
                composable("phone") { PhoneScreen(c) }
                composable("manage") { if (c.account.isAdmin) ManageScreen() else AccountScreen() }
                composable("series/{id}", listOf(navArgument("id") { type = NavType.LongType })) {
                    SeriesScreen(it.arguments!!.getLong("id"))
                }
                composable("book/{id}", listOf(navArgument("id") { type = NavType.LongType })) {
                    BookScreen(it.arguments!!.getLong("id"))
                }
                readerRoute(c)
                composable("collection/{id}", listOf(navArgument("id") { type = NavType.LongType })) {
                    CollectionScreen(it.arguments!!.getLong("id"))
                }
                composable("readlist/{id}", listOf(navArgument("id") { type = NavType.LongType })) {
                    ReadListScreen(it.arguments!!.getLong("id"))
                }
                composable("arc/{id}", listOf(navArgument("id") { type = NavType.LongType })) {
                    ArcScreen(it.arguments!!.getLong("id"))
                }
                composable("account") { AccountScreen() }
                composable("manage/apikeys") { ApiKeysScreen() }
                composable("manage/jobs") { JobsScreen() }
                composable("manage/wanted") { WantedScreen() }
                composable("manage/history") { HistoryScreen() }
                composable("manage/pull") { PullListScreen() }
                composable("manage/libraries") { LibrariesScreen() }
                composable("manage/users") { UsersScreen() }
                composable("manage/settings") { SettingsScreen() }
                composable("manage/settings/{group}") { SettingsGroupScreen(it.arguments?.getString("group").orEmpty()) }
                composable("manage/clients") { ClientsScreen() }
                composable("manage/indexers") { IndexersScreen() }
                composable("manage/notifications") { NotificationsScreen() }
                composable("manage/maintenance") { MaintenanceScreen() }
                composable("manage/trash") { TrashScreen() }
                composable("manage/logs") { LogsScreen() }
            }
        }
    }
}

private fun NavGraphBuilder.readerRoute(c: Connection?) {
    composable("read/{source}/{key}") {
        val source = ReadSource.entries.firstOrNull { s -> s.name.equals(it.arguments?.getString("source"), ignoreCase = true) } ?: ReadSource.PHONE
        ReaderScreen(source, Uri.decode(it.arguments?.getString("key").orEmpty()), c)
    }
}

/** Without an account: sign in, or read files already on the phone. */
@Composable
private fun SignedOutApp(graph: AppGraph) {
    val controller = rememberNavController()
    val nav = remember(controller) { Nav(controller) }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(Unit) { graph.messages.collect { snackbar.showSnackbar(it) } }
    OpenPendingFile(graph, nav)
    CompositionLocalProvider(LocalNav provides nav) {
        Scaffold(contentWindowInsets = WindowInsets(0), snackbarHost = { SnackbarHost(snackbar) }) { padding ->
            NavHost(controller, startDestination = "signin", modifier = Modifier.padding(padding)) {
                composable("signin") { SignInScreen() }
                composable("phone") { PhoneScreen(null) }
                readerRoute(null)
            }
        }
    }
}

/** A file shared from another app ("Open with ComicsCache") opens in the reader. */
@Composable
private fun OpenPendingFile(graph: AppGraph, nav: Nav) {
    val pending by graph.pendingOpen.collectAsStateWithLifecycle()
    LaunchedEffect(pending) {
        val name = pending ?: return@LaunchedEffect
        graph.pendingOpen.value = null
        nav.read(ReadSource.PHONE, name)
    }
}
