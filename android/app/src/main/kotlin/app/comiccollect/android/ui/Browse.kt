@file:OptIn(ExperimentalMaterial3Api::class)

package app.comiccollect.android.ui

import app.comiccollect.android.ui.theme.DexButton
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.comiccollect.android.ui.common.Choice
import app.comiccollect.android.ui.common.Cover
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Loaded
import app.comiccollect.android.ui.common.LocalConnection
import app.comiccollect.android.ui.common.Note
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.SectionTitle
import app.comiccollect.android.ui.common.formatBytes
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.long
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.BookCard
import app.comiccollect.core.api.SeriesCard
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.serialization.json.JsonObject

// ------------------------------------------------------------------ tiles

/** A book's cover with its series and number, as on the web app's shelves. */
@Composable
fun BookTile(card: BookCard, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = LocalConnection.current
    val dex = LocalComiDex.current
    Column(modifier.clickable(onClick = onClick).padding(4.dp)) {
        Cover(c.api.bookThumbUrl(card.book.id).toString(), Modifier.fillMaxWidth(), card.book.displayTitle, card.fraction)
        Spacer(Modifier.height(8.dp))
        if (card.seriesName.isNotBlank()) {
            Text(card.seriesName, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(card.book.displayTitle, style = MaterialTheme.typography.bodySmall, color = dex.textSecondary, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun SeriesTile(card: SeriesCard, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = LocalConnection.current
    val dex = LocalComiDex.current
    val s = card.series
    val fraction = if (s.bookCount > 0) card.readCount.toFloat() / s.bookCount else 0f
    Column(modifier.clickable(onClick = onClick).padding(4.dp)) {
        Cover(c.api.seriesThumbUrl(s.id).toString(), Modifier.fillMaxWidth(), s.name, fraction)
        Spacer(Modifier.height(8.dp))
        Text(s.name, style = MaterialTheme.typography.titleSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
        val detail = listOfNotNull(s.year?.toString(), "${s.bookCount} ${if (s.bookCount == 1L) "book" else "books"}").joinToString(" · ")
        Text(detail, style = MaterialTheme.typography.bodySmall, color = dex.textSecondary, maxLines = 1)
    }
}

@Composable
private fun BookShelf(title: String, books: List<BookCard>) {
    val nav = LocalNav.current
    SectionTitle(title)
    LazyRow(contentPadding = PaddingValues(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(books, key = { it.book.id }) { b -> BookTile(b, Modifier.width(120.dp)) { nav.book(b.book.id) } }
    }
    Spacer(Modifier.height(8.dp))
}

@Composable
private fun SeriesShelf(title: String, series: List<SeriesCard>) {
    val nav = LocalNav.current
    SectionTitle(title)
    LazyRow(contentPadding = PaddingValues(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(series, key = { it.series.id }) { s -> SeriesTile(s, Modifier.width(120.dp)) { nav.series(s.series.id) } }
    }
    Spacer(Modifier.height(8.dp))
}

// ------------------------------------------------------------------ home

@Composable
fun HomeScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    val shelves = rememberLoad(c) { c.api.shelves() }
    val stats = rememberLoad(c) { c.api.stats() }
    Screen(
        "Home",
        actions = {
            IconButton(onClick = { nav.go("search") }) { Icon(Icons.Default.Search, contentDescription = "Search") }
            IconButton(onClick = { shelves.reload(); stats.reload() }) { Icon(Icons.Default.Refresh, contentDescription = "Refresh") }
        },
    ) { p ->
        Loaded(shelves, Modifier.padding(p)) { s ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = p) {
                stats.data?.let { item { StatsRow(it) } }
                if (s.keepReading.isNotEmpty()) item { BookShelf("Keep reading", s.keepReading) }
                if (s.onDeck.isNotEmpty()) item { BookShelf("On deck", s.onDeck) }
                if (s.recentlyAddedBooks.isNotEmpty()) item { BookShelf("Recently added", s.recentlyAddedBooks) }
                if (s.recentlyAddedSeries.isNotEmpty()) item { SeriesShelf("New series", s.recentlyAddedSeries) }
                if (s.keepReading.isEmpty() && s.onDeck.isEmpty() && s.recentlyAddedBooks.isEmpty() && s.recentlyAddedSeries.isEmpty()) {
                    item { Note("Nothing here yet. Once the server has scanned a library, its books show up here.") }
                }
            }
        }
    }
}

@Composable
private fun StatsRow(stats: JsonObject) {
    val dex = LocalComiDex.current
    val parts = listOfNotNull(
        stats.long("series")?.let { "SERIES" to it.toString() },
        stats.long("books")?.let { "BOOKS" to it.toString() },
        stats.long("pages")?.let { "PAGES" to it.toString() },
        stats.long("bytes")?.let { "SIZE" to formatBytes(it) },
        stats.long("wanted")?.let { "WANTED" to it.toString() },
    )
    if (parts.isEmpty()) return
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        for ((label, value) in parts) {
            Column {
                Text(value, style = MaterialTheme.typography.headlineSmall, color = dex.accentPrimary)
                Label(label)
            }
        }
    }
}

// ------------------------------------------------------------------ search

@Composable
fun SearchScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    var text by rememberSaveable { mutableStateOf("") }
    var query by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(text) {
        delay(350)
        query = text.trim()
    }
    Screen("Search", onBack = { nav.back() }) { p ->
        Column(Modifier.padding(p).fillMaxSize()) {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = { Text("Series, books, writers…") },
                singleLine = true,
                leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                trailingIcon = {
                    if (text.isNotEmpty()) IconButton(onClick = { text = "" }) { Icon(Icons.Default.Clear, contentDescription = "Clear") }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            )
            if (query.length < 2) {
                Note("Type at least two letters.")
            } else {
                val results = rememberLoad(c, query) { c.api.search(query) }
                Loaded(results) { r ->
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (r.series.isEmpty() && r.books.isEmpty()) item { Note("Nothing matches “$query”.") }
                        if (r.series.isNotEmpty()) item { SectionTitle("Series (${r.seriesTotal})") }
                        items(r.series, key = { "s" + it.series.id }) { s ->
                            ItemRow(
                                s.series.name,
                                listOfNotNull(s.series.publisher.ifBlank { null }, s.series.year?.toString(), "${s.series.bookCount} books").joinToString(" · "),
                                Modifier.clickable { nav.series(s.series.id) },
                                leading = { Cover(c.api.seriesThumbUrl(s.series.id).toString(), Modifier.width(48.dp)) },
                            )
                        }
                        if (r.books.isNotEmpty()) item { SectionTitle("Books (${r.booksTotal})") }
                        items(r.books, key = { "b" + it.book.id }) { b ->
                            ItemRow(
                                b.book.displayTitle,
                                b.seriesName,
                                Modifier.clickable { nav.book(b.book.id) },
                                leading = { Cover(c.api.bookThumbUrl(b.book.id).toString(), Modifier.width(48.dp), fraction = b.fraction) },
                            )
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ library

private data class SeriesFilters(
    val q: String = "",
    val libraryId: Long? = null,
    val readStatus: String? = null,
    val sort: String? = null,
    val publisher: String? = null,
    val genre: String? = null,
    val language: String? = null,
    val watched: Boolean = false,
)

@Composable
fun LibraryScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val libraries = rememberLoad(c) { c.api.libraries() }
    val facets = rememberLoad(c) { c.api.facets() }

    var text by rememberSaveable { mutableStateOf("") }
    var filters by remember { mutableStateOf(SeriesFilters()) }
    LaunchedEffect(text) {
        delay(350)
        if (filters.q != text.trim()) filters = filters.copy(q = text.trim())
    }

    // Pages of series, loaded as the grid nears its end.
    val items = remember(filters) { mutableStateListOf<SeriesCard>() }
    var page by remember(filters) { mutableIntStateOf(0) }
    var pages by remember(filters) { mutableIntStateOf(1) }
    var total by remember(filters) { mutableLongStateOf(-1) }
    var loading by remember(filters) { mutableStateOf(false) }
    var error by remember(filters) { mutableStateOf<String?>(null) }
    var retry by remember { mutableIntStateOf(0) }
    LaunchedEffect(filters, page, retry) {
        if (page >= pages) return@LaunchedEffect
        loading = true
        try {
            val f = filters
            val r = c.api.series(
                page = page, size = 60, q = f.q.ifBlank { null }, libraryId = f.libraryId, readStatus = f.readStatus,
                sort = f.sort, publisher = f.publisher, genre = f.genre, language = f.language, watched = f.watched,
            )
            items.addAll(r.items.filter { n -> items.none { it.series.id == n.series.id } })
            pages = r.pages
            total = r.total
            error = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = g.explain(e)
        } finally {
            loading = false
        }
    }
    val grid = rememberLazyGridState()
    LaunchedEffect(grid, filters) {
        snapshotFlow { grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 }
            .distinctUntilChanged()
            .collect { last -> if (!loading && error == null && last >= items.size - 12 && page + 1 < pages) page++ }
    }

    Screen("Library", actions = {
        IconButton(onClick = { nav.go("search") }) { Icon(Icons.Default.Search, contentDescription = "Search") }
    }) { p ->
        LazyVerticalGrid(
            columns = GridCells.Adaptive(112.dp),
            state = grid,
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = p.calculateTopPadding() + 4.dp, bottom = p.calculateBottomPadding() + 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                Column {
                    OutlinedTextField(
                        value = text,
                        onValueChange = { text = it },
                        placeholder = { Text("Filter by name") },
                        singleLine = true,
                        leadingIcon = { Icon(Icons.Default.Search, contentDescription = null) },
                        trailingIcon = {
                            if (text.isNotEmpty()) IconButton(onClick = { text = "" }) { Icon(Icons.Default.Clear, contentDescription = "Clear") }
                        },
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp),
                    )
                    Row(
                        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 8.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        val libs = libraries.data.orEmpty()
                        if (libs.size > 1) {
                            Choice("Library", filters.libraryId, listOf<Pair<Long?, String>>(null to "All") + libs.map { it.id to it.name }, { filters = filters.copy(libraryId = it) })
                        }
                        Choice(
                            "Sort", filters.sort,
                            listOf(null to "Name", "added" to "Recently added", "updated" to "Recently updated", "year" to "Year", "books" to "Most books"),
                            { filters = filters.copy(sort = it) },
                        )
                        Choice(
                            "Show", filters.readStatus,
                            listOf(null to "Everything", "unread" to "Unread", "in_progress" to "In progress", "read" to "Read"),
                            { filters = filters.copy(readStatus = it) },
                        )
                        FilterChip(selected = filters.watched, onClick = { filters = filters.copy(watched = !filters.watched) }, label = { Text("Watched") })
                        val fc = facets.data
                        if (fc != null) {
                            if (fc.publishers.isNotEmpty()) Choice("Publisher", filters.publisher, listOf<Pair<String?, String>>(null to "Any") + fc.publishers.map { it to it }, { filters = filters.copy(publisher = it) })
                            if (fc.genres.isNotEmpty()) Choice("Genre", filters.genre, listOf<Pair<String?, String>>(null to "Any") + fc.genres.map { it to it }, { filters = filters.copy(genre = it) })
                            if (fc.languages.size > 1) Choice("Language", filters.language, listOf<Pair<String?, String>>(null to "Any") + fc.languages.map { it to it }, { filters = filters.copy(language = it) })
                        }
                    }
                    if (total >= 0) Label("$total series", Modifier.padding(horizontal = 4.dp, vertical = 4.dp))
                }
            }
            items(items, key = { it.series.id }) { s -> SeriesTile(s) { nav.series(s.series.id) } }
            item(span = { GridItemSpan(maxLineSpan) }) {
                Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                    when {
                        loading -> CircularProgressIndicator()
                        error != null -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Text(error.orEmpty(), color = dex.danger)
                            DexButton("TRY AGAIN", onClick = { retry++ }, small = true)
                        }
                        total == 0L -> Text("No series match.", fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}
