package com.wordperch.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.Text

@Composable
internal fun TailnetOnboarding(
    autoConnect: Boolean,
    initialError: String = "",
    onSelect: (String) -> Unit,
    onOpenLegacy: () -> Unit,
) {
    val context = LocalContext.current
    var scanVersion by remember { mutableIntStateOf(0) }
    var scanning by remember { mutableStateOf(true) }
    var result by remember { mutableStateOf<TailnetScanResult?>(null) }
    var showManual by remember { mutableStateOf(false) }
    var manualAddress by remember { mutableStateOf("https://") }
    var error by remember { mutableStateOf(initialError) }

    LaunchedEffect(scanVersion) {
        scanning = true
        error = ""
        val discovered = discoverTailnetWordPerchServers(context)
        result = discovered
        scanning = false
        val ready = discovered.servers.filter { it.libraryConfigured && !it.incompatible }
        if (autoConnect && scanVersion == 0 && ready.size == 1 && discovered.servers.size == 1) {
            onSelect(ready.first().baseUrl)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xff0b0c0e))
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 64.dp, vertical = 48.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Text("WordPerch TV", fontSize = 36.sp, color = Color(0xfff4f4f5))

        if (scanning) {
            Text(
                "Scanning your Tailscale tailnet for WordPerch…",
                fontSize = 20.sp,
                color = Color(0xffa1a1aa),
            )
        } else {
            val scan = result
            val subtitle = when {
                scan == null -> "Unable to check network state."
                scan.tailnetDomain == null && scan.peersScanned == 0 ->
                    "Tailscale is not active on this TV. Connect Tailscale or enter your private WordPerch HTTPS address."
                scan.servers.isEmpty() ->
                    "No WordPerch 2.0 server found on ${scan.tailnetDomain ?: "your tailnet"} (${scan.peersScanned} peers checked)."
                else ->
                    "Select a WordPerch server on ${scan.tailnetDomain ?: "your tailnet"} to show its pairing QR code:"
            }
            Text(subtitle, fontSize = 20.sp, color = Color(0xffd4d4d8))

            if (error.isNotEmpty()) {
                Text(error, fontSize = 18.sp, color = Color(0xfffca5a5))
            }

            scan?.servers?.forEach { server ->
                val status = when {
                    server.incompatible -> "Update required"
                    server.libraryConfigured -> "Ready to pair"
                    else -> "Setup incomplete"
                }
                Button(onClick = { onSelect(server.baseUrl) }) {
                    Text("${server.baseUrl}  ·  $status")
                }
            }

            Row(
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Button(onClick = { scanVersion++ }) {
                    Text("Scan tailnet again")
                }
                OutlinedButton(onClick = { showManual = !showManual }) {
                    Text(if (showManual) "Hide address entry" else "Enter server address")
                }
                OutlinedButton(onClick = onOpenLegacy) {
                    Text("Legacy workspace")
                }
            }

            if (showManual) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        "Private WordPerch HTTPS address (for example https://wordperch.tailnet.ts.net):",
                        fontSize = 16.sp,
                        color = Color(0xffa1a1aa),
                    )
                    BasicTextField(
                        value = manualAddress,
                        onValueChange = { manualAddress = it },
                        singleLine = true,
                        textStyle = TextStyle(color = Color(0xfff4f4f5), fontSize = 20.sp),
                        cursorBrush = SolidColor(Color(0xfff4f4f5)),
                        modifier = Modifier
                            .fillMaxWidth(0.75f)
                            .border(1.dp, Color(0xff52525b))
                            .padding(14.dp),
                    )
                    Button(onClick = {
                        val cleaned = manualAddress.trim()
                        if (displayUrl(cleaned) == null) {
                            error = "Enter a valid private HTTPS WordPerch address."
                        } else {
                            error = ""
                            onSelect(cleaned)
                        }
                    }) {
                        Text("Connect")
                    }
                }
            }
        }
    }
}
