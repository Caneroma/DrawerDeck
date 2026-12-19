package com.rijhan.deck.ui.pairing

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.barcode.BarcodeScanner
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.core.net.parsePairingUri
import com.rijhan.deck.ui.components.DeckPrimaryButton
import com.rijhan.deck.ui.components.DeckSecondaryButton
import com.rijhan.deck.ui.components.pressScale
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckScrim
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSpacing
import com.rijhan.deck.ui.theme.DeckSurfaceRaised
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckPrimary
import com.rijhan.deck.ui.theme.DeckText
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

private const val INVALID_QR_MESSAGE = "That QR code is not a Deck pairing code."

@Composable
fun QrScannerScreen(
    onPayload: (PairingPayload) -> Unit,
    onManualEntry: () -> Unit,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    var hasPermission by remember {
        mutableStateOf(
            context.checkSelfPermission(Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var permissionDenied by rememberSaveable { mutableStateOf(false) }
    var qrError by remember { mutableStateOf<String?>(null) }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasPermission = granted
        permissionDenied = !granted
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        if (hasPermission) {
            CameraPreview(
                onPayload = { payload ->
                    qrError = null
                    onPayload(payload)
                },
                onInvalidQr = { qrError = INVALID_QR_MESSAGE },
                onCameraError = { qrError = it },
                modifier = Modifier.fillMaxSize(),
            )
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .safeDrawingPadding()
                .padding(DeckSpacing.lg),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(DeckScrim, DeckShapes.control)
                    .padding(
                        start = DeckSpacing.lg,
                        end = DeckSpacing.xs,
                        top = DeckSpacing.xs,
                        bottom = DeckSpacing.xs,
                    ),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
            ) {
                Text(
                    text = "Scan QR on PC",
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = DeckText,
                    maxLines = 1,
                    modifier = Modifier.weight(1f),
                )
                ScrimActionButton(
                    text = "Close",
                    onClick = onClose,
                    contentColor = DeckText,
                    containerColor = Color.Transparent,
                )
            }

            if (hasPermission) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentAlignment = Alignment.Center,
                ) {
                    ViewfinderBrackets(
                        modifier = Modifier
                            .fillMaxWidth(0.68f)
                            .aspectRatio(1f),
                    )
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                ) {
                    Surface(
                        color = DeckScrim,
                        shape = DeckShapes.banner,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = "Point the camera at the QR code shown by deck-host.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = DeckText,
                            modifier = Modifier.padding(
                                horizontal = DeckSpacing.lg,
                                vertical = DeckSpacing.sm,
                            ),
                        )
                    }
                    qrError?.let { message ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(DeckShapes.banner)
                                .background(DeckScrim)
                                .border(1.dp, DeckDanger.copy(alpha = 0.55f), DeckShapes.banner)
                                .padding(
                                    horizontal = DeckSpacing.md,
                                    vertical = DeckSpacing.sm,
                                ),
                            horizontalArrangement = Arrangement.spacedBy(DeckSpacing.sm),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(
                                modifier = Modifier
                                    .width(3.dp)
                                    .height(18.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(DeckDanger),
                            )
                            Text(
                                text = message,
                                style = MaterialTheme.typography.bodyMedium,
                                color = DeckDanger,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                    Row(modifier = Modifier.fillMaxWidth()) {
                        ScrimActionButton(
                            text = "Enter link manually",
                            onClick = onManualEntry,
                            contentColor = DeckPrimary,
                        )
                    }
                }
            } else {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(top = 28.dp),
                    verticalArrangement = Arrangement.spacedBy(DeckSpacing.lg),
                ) {
                    if (permissionDenied) {
                        Text(
                            text = "Camera access was denied",
                            style = MaterialTheme.typography.headlineMedium,
                            color = DeckText,
                        )
                        Text(
                            text = "Deck needs the camera to scan the pairing QR code. Allow camera access in system settings, or enter the pairing link manually.",
                            style = MaterialTheme.typography.bodyLarge,
                            color = DeckMuted,
                        )
                        DeckPrimaryButton(
                            text = "Enter link manually",
                            onClick = onManualEntry,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        DeckSecondaryButton(
                            text = "Allow camera",
                            onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    } else {
                        Text(
                            text = "Allow camera access",
                            style = MaterialTheme.typography.headlineMedium,
                            color = DeckText,
                        )
                        Text(
                            text = "Deck uses the camera to scan the one-time pairing QR code shown on your PC. Nothing is uploaded.",
                            style = MaterialTheme.typography.bodyLarge,
                            color = DeckMuted,
                        )
                        DeckPrimaryButton(
                            text = "Allow camera",
                            onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        DeckSecondaryButton(
                            text = "Enter link manually",
                            onClick = onManualEntry,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ScrimActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    contentColor: Color = DeckText,
    containerColor: Color = DeckScrim,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val backgroundColor by animateColorAsState(
        targetValue = if (pressed) DeckSurfaceRaised else containerColor,
        animationSpec = tween(durationMillis = 100, easing = FastOutSlowInEasing),
        label = "scrimButtonBackground",
    )
    Box(
        modifier = modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
            .pressScale(interaction)
            .clip(DeckShapes.banner)
            .background(backgroundColor)
            .clickable(
                interactionSource = interaction,
                indication = LocalIndication.current,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = DeckSpacing.lg, vertical = DeckSpacing.sm),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Medium),
            color = contentColor,
            maxLines = 1,
        )
    }
}

@Composable
private fun ViewfinderBrackets(modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val strokeWidth = 3.dp.toPx()
        val shadowWidth = 5.5.dp.toPx()
        val arm = (size.minDimension * 0.15f).coerceAtMost(32.dp.toPx())
        val inset = strokeWidth
        val w = size.width
        val h = size.height

        fun drawBracketSet(color: Color, width: Float, offset: Float) {
            val s = inset + offset
            // Top-left
            drawLine(color, Offset(s, s), Offset(s + arm, s), width, StrokeCap.Round)
            drawLine(color, Offset(s, s), Offset(s, s + arm), width, StrokeCap.Round)
            // Top-right
            drawLine(color, Offset(w - s, s), Offset(w - s - arm, s), width, StrokeCap.Round)
            drawLine(color, Offset(w - s, s), Offset(w - s, s + arm), width, StrokeCap.Round)
            // Bottom-left
            drawLine(color, Offset(s, h - s), Offset(s + arm, h - s), width, StrokeCap.Round)
            drawLine(color, Offset(s, h - s), Offset(s, h - s - arm), width, StrokeCap.Round)
            // Bottom-right
            drawLine(color, Offset(w - s, h - s), Offset(w - s - arm, h - s), width, StrokeCap.Round)
            drawLine(color, Offset(w - s, h - s), Offset(w - s, h - s - arm), width, StrokeCap.Round)
        }

        drawBracketSet(
            color = Color.Black.copy(alpha = 0.55f),
            width = shadowWidth,
            offset = 0f,
        )
        drawBracketSet(
            color = DeckPrimary,
            width = strokeWidth,
            offset = 0f,
        )
    }
}

@Composable
private fun CameraPreview(
    onPayload: (PairingPayload) -> Unit,
    onInvalidQr: () -> Unit,
    onCameraError: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val previewView = remember(context) {
        PreviewView(context).apply {
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
            scaleType = PreviewView.ScaleType.FILL_CENTER
        }
    }
    val currentOnPayload by rememberUpdatedState(onPayload)
    val currentOnInvalidQr by rememberUpdatedState(onInvalidQr)
    val currentOnCameraError by rememberUpdatedState(onCameraError)

    AndroidView(
        factory = { previewView },
        modifier = modifier,
    )

    DisposableEffect(lifecycleOwner, context, previewView) {
        val disposed = AtomicBoolean(false)
        val delivered = AtomicBoolean(false)
        val mainExecutor = ContextCompat.getMainExecutor(context)
        val analysisExecutor = Executors.newSingleThreadExecutor()
        val scanner = BarcodeScanning.getClient(
            BarcodeScannerOptions.Builder()
                .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
                .build(),
        )
        val providerFuture = ProcessCameraProvider.getInstance(context)
        val bindListener = Runnable {
            if (disposed.get()) return@Runnable
            try {
                val provider = providerFuture.get()
                if (disposed.get()) return@Runnable
                val preview = Preview.Builder().build().also {
                    it.setSurfaceProvider(previewView.surfaceProvider)
                }
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                analysis.setAnalyzer(analysisExecutor) { imageProxy ->
                    analyzeImage(
                        imageProxy = imageProxy,
                        scanner = scanner,
                        mainExecutor = mainExecutor,
                        delivered = delivered,
                        disposed = disposed,
                        onPayload = { payload -> currentOnPayload(payload) },
                        onInvalidQr = { currentOnInvalidQr() },
                    )
                }
                provider.unbindAll()
                provider.bindToLifecycle(
                    lifecycleOwner,
                    CameraSelector.DEFAULT_BACK_CAMERA,
                    preview,
                    analysis,
                )
            } catch (_: Exception) {
                if (!disposed.get()) {
                    currentOnCameraError(
                        "Could not start the camera. Enter the pairing link manually instead.",
                    )
                }
            }
        }
        providerFuture.addListener(bindListener, mainExecutor)

        onDispose {
            disposed.set(true)
            try {
                if (providerFuture.isDone) {
                    providerFuture.get().unbindAll()
                }
            } catch (_: Exception) {
                // Provider was never available or already released.
            }
            try {
                analysisExecutor.shutdown()
            } catch (_: Exception) {
                // Executor already shut down.
            }
            try {
                scanner.close()
            } catch (_: Exception) {
                // Scanner already closed.
            }
        }
    }
}

private fun analyzeImage(
    imageProxy: ImageProxy,
    scanner: BarcodeScanner,
    mainExecutor: Executor,
    delivered: AtomicBoolean,
    disposed: AtomicBoolean,
    onPayload: (PairingPayload) -> Unit,
    onInvalidQr: () -> Unit,
) {
    val mediaImage = imageProxy.image
    if (mediaImage == null || disposed.get() || delivered.get()) {
        imageProxy.close()
        return
    }
    val input = try {
        InputImage.fromMediaImage(mediaImage, imageProxy.imageInfo.rotationDegrees)
    } catch (_: Exception) {
        imageProxy.close()
        return
    }
    try {
        scanner.process(input)
            .addOnSuccessListener(mainExecutor) { barcodes ->
                if (disposed.get() || delivered.get()) return@addOnSuccessListener
                val raw = barcodes.firstNotNullOfOrNull { barcode ->
                    barcode.rawValue?.trim()?.takeIf { it.isNotEmpty() }
                } ?: return@addOnSuccessListener
                val payload = parsePairingUri(raw)
                if (payload != null) {
                    if (delivered.compareAndSet(false, true)) {
                        onPayload(payload)
                    }
                } else {
                    onInvalidQr()
                }
            }
            .addOnCompleteListener(mainExecutor) { imageProxy.close() }
    } catch (_: Exception) {
        imageProxy.close()
    }
}
