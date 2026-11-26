package app.comiccollect.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import app.comiccollect.android.data.Account
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.android.ui.theme.pop
import app.comiccollect.core.api.ComicCollectApi
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

@Composable
fun SignInScreen() {
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    var server by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var busy by rememberSaveable { mutableStateOf(false) }
    var error by rememberSaveable { mutableStateOf<String?>(null) }

    LaunchedEffect(Unit) {
        val (s, u) = g.session.lastSignIn.first()
        if (server.isEmpty()) server = s
        if (username.isEmpty()) username = u
    }

    fun signIn() {
        if (busy) return
        error = null
        val url = ComicCollectApi.normalizeServerUrl(server)
        if (url == null) {
            error = "Type the server's address, for example 192.168.1.20:8080"
            return
        }
        if (username.isBlank() || password.isEmpty()) {
            error = "Type your user name and password"
            return
        }
        busy = true
        scope.launch {
            try {
                val api = ComicCollectApi(url.toString())
                val reply = api.login(username.trim(), password, remember = true)
                password = ""
                g.session.signedIn(Account(api.baseUrl.toString(), reply.user.username.ifBlank { username.trim() }, reply.token, reply.user.isAdmin))
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                error = e.message ?: "Couldn't sign in"
            } finally {
                busy = false
            }
        }
    }

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().imePadding().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Spacer(Modifier.height(24.dp))
        Text("COMICCOLLECT", style = MaterialTheme.typography.displaySmall, color = dex.accentPrimary)
        Text("Sign in to your ComicCollect server to read and manage your library.", style = MaterialTheme.typography.bodyLarge)
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = server,
            onValueChange = { server = it },
            label = { Text("Server address") },
            placeholder = { Text("192.168.1.20:8080") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Next),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = username,
            onValueChange = { username = it },
            label = { Text("User name") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = password,
            onValueChange = { password = it },
            label = { Text("Password") },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { signIn() }),
            modifier = Modifier.fillMaxWidth(),
        )
        error?.let { Text(it, color = dex.danger, style = MaterialTheme.typography.bodyMedium) }
        Button(onClick = { signIn() }, enabled = !busy, modifier = Modifier.fillMaxWidth().height(52.dp).pop(dex, offset = 3.dp)) {
            if (busy) CircularProgressIndicator(Modifier.height(20.dp), strokeWidth = 2.dp) else Text("SIGN IN")
        }
        Text(
            "You stay signed in on this phone until you sign out. Your password isn't kept, only the server's sign-in token.",
            style = MaterialTheme.typography.bodySmall,
            color = dex.textSecondary,
        )
        Spacer(Modifier.height(16.dp))
        OutlinedButton(onClick = { nav.go("phone") }, modifier = Modifier.fillMaxWidth()) { Text("READ FILES ON THIS PHONE") }
    }
}
