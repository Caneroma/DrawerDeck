package com.rijhan.deck

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.settings.InputSettings
import com.rijhan.deck.core.settings.ThemeCache
import com.rijhan.deck.ui.DeckHomeScreen
import com.rijhan.deck.ui.pairing.PairingLinkRoute
import com.rijhan.deck.ui.pairing.PairingScreen
import com.rijhan.deck.ui.pairing.QrScannerScreen
import com.rijhan.deck.ui.pairing.routePairingLink
import com.rijhan.deck.ui.theme.DeckPaletteState
import com.rijhan.deck.ui.theme.DeckPalettes
import com.rijhan.deck.ui.theme.DeckTheme
import kotlinx.coroutines.flow.first

class MainActivity : ComponentActivity() {
    private var incomingLink by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )
        // Paint the saved theme before the first frame. The cache is written whenever the setting is saved.
        DeckPaletteState.current = DeckPalettes.byId(ThemeCache.read(this))
        if (savedInstanceState == null) {
            incomingLink = pairingLinkFrom(intent)
        }
        val app = application as DeckApplication
        val controller = app.controller
        setContent {
            val settings by app.settingsStore.settings.collectAsStateWithLifecycle(
                initialValue = InputSettings(themeId = DeckPaletteState.current.id),
            )
            // Above DeckTheme so the whole tree, including the Material scheme, follows the saved theme.
            SideEffect {
                DeckPaletteState.current = DeckPalettes.byId(settings.themeId)
            }
            DeckTheme {
                val state by controller.state.collectAsStateWithLifecycle()
                DeckRoot(
                    controller = controller,
                    state = state,
                    incomingLink = incomingLink,
                    onIncomingLinkHandled = { incomingLink = null },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        pairingLinkFrom(intent)?.let { incomingLink = it }
    }

    private fun pairingLinkFrom(intent: Intent?): String? {
        if (intent?.action != Intent.ACTION_VIEW) return null
        return intent.dataString?.takeIf { it.isNotBlank() }
    }
}

@Composable
fun DeckRoot(
    controller: DeckController,
    state: DeckState,
    incomingLink: String? = null,
    onIncomingLinkHandled: () -> Unit = {},
) {
    val context = LocalContext.current
    var showScanner by rememberSaveable { mutableStateOf(false) }
    var notificationAsked by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(incomingLink) {
        val link = incomingLink ?: return@LaunchedEffect
        controller.hostLoaded.first { it }
        val route = routePairingLink(link, controller.state.value.pairedHost?.hostId)
        when (route) {
            is PairingLinkRoute.Pair -> {
                showScanner = false
                controller.pair(route.payload)
            }

            is PairingLinkRoute.Note -> {
                Toast.makeText(context.applicationContext, route.message, Toast.LENGTH_LONG).show()
            }

            PairingLinkRoute.None -> Unit
        }
        onIncomingLinkHandled()
    }

    val notificationLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Best effort: the connection and notification still work. */ }

    val paired = state.pairedHost != null

    LaunchedEffect(paired) {
        val serviceIntent = Intent(context, DeckForegroundService::class.java)
        if (paired) {
            context.startForegroundService(serviceIntent)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                !notificationAsked &&
                context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED
            ) {
                notificationAsked = true
                notificationLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        } else {
            context.stopService(serviceIntent)
        }
    }

    if (state.pairedHost == null) {
        if (showScanner) {
            QrScannerScreen(
                onPayload = { payload ->
                    controller.pair(payload)
                    showScanner = false
                },
                onManualEntry = { showScanner = false },
                onClose = { showScanner = false },
            )
        } else {
            PairingScreen(
                controller = controller,
                state = state,
                onScanQr = { showScanner = true },
            )
        }
    } else {
        DeckHomeScreen(
            controller = controller,
            state = state,
        )
    }
}
