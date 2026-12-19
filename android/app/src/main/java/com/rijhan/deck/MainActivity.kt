package com.rijhan.deck

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.rijhan.deck.core.control.DeckController
import com.rijhan.deck.core.control.DeckState
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.ui.pairing.PairingScreen
import com.rijhan.deck.ui.pairing.QrScannerScreen
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckMonoNumeric
import com.rijhan.deck.ui.theme.DeckTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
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
        PlaceholderHome(
            controller = controller,
            state = state,
        )
    }
}

@Composable
private fun PlaceholderHome(
    controller: DeckController,
    state: DeckState,
) {
    val host = state.pairedHost ?: return
    val context = LocalContext.current
    var showForgetDialog by rememberSaveable { mutableStateOf(false) }
    val ready = state.connection is ConnectionState.Ready
    val failureReason = (state.connection as? ConnectionState.Failed)?.reason

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .safeDrawingPadding()
            .padding(24.dp),
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = "Deck",
                        style = MaterialTheme.typography.displaySmall,
                        color = MaterialTheme.colorScheme.onBackground,
                    )
                    Text(
                        text = "Paired host",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Surface(
                    color = MaterialTheme.colorScheme.surface,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Text(
                        text = connectionLabel(state.connection),
                        style = MaterialTheme.typography.labelLarge,
                        color = if (ready) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    )
                }
            }

            Surface(
                color = MaterialTheme.colorScheme.surface,
                shape = RoundedCornerShape(14.dp),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = host.hostName,
                        style = MaterialTheme.typography.headlineMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Text(
                        text = connectionLabel(state.connection),
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    if (failureReason != null) {
                        Text(
                            text = failureReason,
                            style = MaterialTheme.typography.bodyMedium,
                            color = DeckDanger,
                        )
                    }
                    val rtt = state.rttMs
                    if (ready && rtt != null) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = "RTT",
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Text(
                                text = "$rtt ms",
                                style = DeckMonoNumeric,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                    }
                }
            }

            Text(
                text = "Instrument home screen coming next. The connection stays ready while Deck is paired.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Spacer(modifier = Modifier.weight(1f))

            OutlinedButton(
                onClick = { showForgetDialog = true },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp),
            ) {
                Text("Forget host", color = DeckDanger)
            }
        }
    }

    if (showForgetDialog) {
        AlertDialog(
            onDismissRequest = { showForgetDialog = false },
            title = { Text("Forget host?") },
            text = {
                Text(
                    "Deck will disconnect from ${host.hostName} and remove this pairing. " +
                        "You will need a new QR code from the PC to reconnect.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showForgetDialog = false
                        controller.unpair()
                        context.stopService(Intent(context, DeckForegroundService::class.java))
                    },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Forget host", color = DeckDanger)
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showForgetDialog = false },
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text("Cancel")
                }
            },
        )
    }
}

private fun connectionLabel(connection: ConnectionState): String = when (connection) {
    ConnectionState.Disconnected -> "Disconnected"
    ConnectionState.Connecting -> "Connecting"
    ConnectionState.Pairing -> "Pairing"
    ConnectionState.AwaitingApproval -> "Waiting for approval"
    ConnectionState.Authenticating -> "Signing in"
    is ConnectionState.Ready -> "Connected"
    is ConnectionState.Reconnecting -> "Reconnecting"
    is ConnectionState.Failed -> "Failed"
}
