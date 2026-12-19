package com.rijhan.deck

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.ui.DeckHomeScreen
import com.rijhan.deck.ui.pairing.PairingScreen
import com.rijhan.deck.ui.pairing.QrScannerScreen
import com.rijhan.deck.ui.theme.DeckTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )
        val controller = (application as DeckApplication).controller
        setContent {
            DeckTheme {
                val state by controller.state.collectAsStateWithLifecycle()
                DeckRoot(controller = controller, state = state)
            }
        }
    }
}

@Composable
fun DeckRoot(
    controller: DeckController,
    state: DeckState,
) {
    val context = LocalContext.current
    var showScanner by rememberSaveable { mutableStateOf(false) }
    var notificationAsked by rememberSaveable { mutableStateOf(false) }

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
