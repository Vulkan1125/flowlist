package dev.flowlist.android.ui

import android.net.Uri
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.BorderStroke
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import dev.flowlist.android.data.parsePairingQr

@Composable
fun PairingScreen(
    busy: Boolean,
    error: String?,
    onUseLocal: () -> Unit,
    onPair: (String, String) -> Unit,
    onPairBases: (List<String>, String) -> Unit,
) {
    val colors = flow
    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 28.dp),
    ) {
        Spacer(modifier = Modifier.height(72.dp))
        Box(
            modifier = Modifier
                .size(76.dp)
                .clip(RoundedCornerShape(26.dp))
                .background(colors.accent),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.Check,
                contentDescription = null,
                tint = colors.onAccent,
                modifier = Modifier.size(36.dp),
            )
        }
        Spacer(modifier = Modifier.height(24.dp))
        Text(
            text = "Flowlist",
            style = MaterialTheme.typography.displayLarge,
            color = colors.ink,
        )
        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = "Keep your library on this phone. It works on its own, and can sync with Flowlist on your Mac when you have one. No account and nothing leaves your devices.",
            style = MaterialTheme.typography.bodyLarge,
            color = colors.faint,
            lineHeight = 24.sp,
        )
        Spacer(modifier = Modifier.height(28.dp))
        Button(
            onClick = onUseLocal,
            enabled = !busy,
            shape = CircleShape,
            colors = ButtonDefaults.buttonColors(
                containerColor = colors.accent,
                contentColor = colors.onAccent,
                disabledContainerColor = colors.field,
                disabledContentColor = colors.faint,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp),
        ) {
            Text(
                if (busy) "Opening…" else "Use Flowlist on this phone",
                style = MaterialTheme.typography.labelLarge,
            )
        }
        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = "Starts a library stored on this phone. You can connect a Mac later in Settings.",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
            modifier = Modifier.padding(horizontal = 8.dp),
        )
        Spacer(modifier = Modifier.height(28.dp))

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = FlowCardShape,
            color = colors.card,
            border = BorderStroke(1.dp, colors.hairline.copy(alpha = 0.7f)),
        ) {
            Column(modifier = Modifier.padding(18.dp)) {
                Text(
                    text = "Or sync with a Mac",
                    style = MaterialTheme.typography.titleLarge,
                    color = colors.ink,
                )
                Spacer(modifier = Modifier.height(14.dp))
                MacPairingForm(
                    busy = busy,
                    error = error,
                    onPair = onPair,
                    onPairBases = onPairBases,
                )
            }
        }

        Spacer(modifier = Modifier.height(64.dp))
        Text(
            text = "Local-first · no cloud · no telemetry",
            style = MaterialTheme.typography.labelSmall,
            color = colors.faint,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(28.dp))
    }
}

/// Address / pairing-code form shared by the welcome screen and Settings →
/// Connection when adding a Mac to an existing phone library.
@Composable
fun MacPairingForm(
    busy: Boolean,
    error: String?,
    onPair: (String, String) -> Unit,
    onPairBases: (List<String>, String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = flow
    var address by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    var help by rememberSaveable { mutableStateOf(false) }
    var scanError by rememberSaveable { mutableStateOf<String?>(null) }
    val canPair = address.isNotBlank() && code.trim().length >= 4 && !busy
    val context = LocalContext.current

    fun scan() {
        scanError = null
        val options = GmsBarcodeScannerOptions.Builder()
            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
            .enableAutoZoom()
            .build()
        GmsBarcodeScanning.getClient(context, options)
            .startScan()
            .addOnSuccessListener { barcode ->
                val parsed = barcode.rawValue?.let(::parsePairingQr)
                if (parsed == null) {
                    scanError = "That QR code isn't a Flowlist pairing code."
                    return@addOnSuccessListener
                }
                address = parsed.addresses.first()
                code = parsed.code
                onPairBases(parsed.addresses, parsed.code)
            }
            .addOnFailureListener {
                scanError = "Couldn't open the QR scanner. Enter the address and code instead."
            }
    }

    Column(modifier = modifier) {
        OutlinedButton(
            onClick = { scan() },
            enabled = !busy,
            shape = CircleShape,
            border = BorderStroke(1.dp, colors.hairline),
            colors = ButtonDefaults.outlinedButtonColors(
                containerColor = colors.sheet,
                contentColor = colors.ink,
            ),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
            modifier = Modifier
                .fillMaxWidth()
                .height(50.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.QrCodeScanner,
                contentDescription = null,
                modifier = Modifier.size(18.dp),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                "Scan QR code on your Mac",
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
            )
        }
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = "or enter the details manually",
            style = MaterialTheme.typography.labelMedium,
            color = colors.faint,
        )
        Spacer(modifier = Modifier.height(12.dp))
        OutlinedTextField(
            value = address,
            onValueChange = { address = it },
            label = { Text("This Mac's address") },
            placeholder = { Text("192.168.1.33:7777") },
            singleLine = true,
            enabled = !busy,
            keyboardOptions = KeyboardOptions(
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Next,
            ),
            shape = FlowFieldShape,
            colors = fieldColors(),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(modifier = Modifier.height(12.dp))
        OutlinedTextField(
            value = code,
            onValueChange = { value ->
                code = value.filter { it.isDigit() }.take(6)
            },
            label = { Text("Pairing code") },
            placeholder = { Text("123456") },
            singleLine = true,
            enabled = !busy,
            keyboardOptions = KeyboardOptions(
                keyboardType = KeyboardType.NumberPassword,
                imeAction = ImeAction.Done,
            ),
            shape = FlowFieldShape,
            colors = fieldColors(),
            modifier = Modifier.fillMaxWidth(),
        )

        val shownError = scanError ?: error
        if (shownError != null) {
            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = shownError,
                style = MaterialTheme.typography.labelMedium,
                color = colors.danger,
            )
        }

        Spacer(modifier = Modifier.height(20.dp))
        Button(
            onClick = { onPair(address, code) },
            enabled = canPair,
            shape = CircleShape,
            colors = ButtonDefaults.buttonColors(
                containerColor = colors.accent,
                contentColor = colors.onAccent,
                disabledContainerColor = colors.field,
                disabledContentColor = colors.faint,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
        ) {
            if (busy) {
                CircularProgressIndicator(
                    modifier = Modifier.size(18.dp),
                    strokeWidth = 2.dp,
                    color = colors.faint,
                )
                Spacer(modifier = Modifier.size(10.dp))
                Text("Pairing…")
            } else {
                Text("Pair", fontWeight = FontWeight.Medium)
            }
        }

        Spacer(modifier = Modifier.height(22.dp))
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable { help = !help }
                .padding(vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Where do I find these?",
                style = MaterialTheme.typography.labelLarge,
                color = colors.ink,
            )
            Text(
                text = if (help) "Hide" else "Show",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
            )
        }
        AnimatedVisibility(visible = help) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(colors.sheet)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                HelpLine("1", "On your Mac, open Flowlist → Settings (⌘,) → Mobile.")
                HelpLine("2", "Turn on “Serve to my phone”. The login server keeps syncing when the window closes.")
                HelpLine("3", "Type one of the addresses shown there, then the six-digit pairing code.")
            }
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "Both devices need the same Wi-Fi, or both on Tailscale.",
                style = MaterialTheme.typography.labelMedium,
                color = colors.faint,
            )
        }
    }
}

@Composable
private fun HelpLine(number: String, text: String) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = number,
            style = MaterialTheme.typography.labelSmall,
            color = flow.faint,
            modifier = Modifier.padding(top = 2.dp),
        )
        Text(
            text = text,
            style = MaterialTheme.typography.labelMedium,
            color = flow.ink,
            lineHeight = 18.sp,
        )
    }
}

@Composable
private fun fieldColors() = OutlinedTextFieldDefaults.colors(
    focusedBorderColor = flow.accent,
    unfocusedBorderColor = Color.Transparent,
    disabledBorderColor = Color.Transparent,
    focusedLabelColor = flow.faint,
    unfocusedLabelColor = flow.faint,
    cursorColor = flow.accent,
    focusedTextColor = flow.ink,
    unfocusedTextColor = flow.ink,
    focusedContainerColor = flow.sheet,
    unfocusedContainerColor = flow.sheet,
    disabledContainerColor = flow.sheet,
    focusedPlaceholderColor = flow.faint,
    unfocusedPlaceholderColor = flow.faint,
)

