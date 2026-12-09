package com.wordperch.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
import androidx.tv.material3.OutlinedButton
import androidx.tv.material3.OutlinedButtonDefaults
import androidx.tv.material3.Text

private val CinemaBgTop = Color(0xff0c1015)
private val CinemaBgBottom = Color(0xff121b20)
private val CinemaCardBg = Color(0xff192129)
private val CinemaBorder = Color(0xff38424b)
private val CinemaInk = Color(0xfff7f9fa)
private val CinemaMuted = Color(0xffc0ccd1)
private val CinemaAccent = Color(0xffa2e0d2)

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
            .background(Brush.verticalGradient(listOf(CinemaBgTop, CinemaBgBottom)))
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 72.dp, vertical = 52.dp),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .border(1.dp, CinemaInk.copy(alpha = 0.85f), RoundedCornerShape(9.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    "W",
                    fontFamily = FontFamily.Serif,
                    fontSize = 22.sp,
                    color = CinemaInk,
                )
            }
            Text(
                "Wordperch",
                fontSize = 26.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.5).sp,
                color = CinemaInk,
            )
        }

        Spacer(Modifier.height(12.dp))

        Text(
            "TAILSCALE AUTO-DISCOVERY",
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 2.2.sp,
            color = CinemaAccent,
        )

        if (scanning) {
            Text(
                "Finding your library",
                fontFamily = FontFamily.Serif,
                fontSize = 54.sp,
                lineHeight = 58.sp,
                color = CinemaInk,
            )
            Text(
                "Scanning your private Tailscale tailnet for WordPerch…",
                fontSize = 20.sp,
                color = CinemaMuted,
            )
        } else {
            val scan = result
            val headline = when {
                scan != null && scan.servers.isNotEmpty() -> "Choose your server"
                scan?.tailnetDomain == null && (scan?.peersScanned ?: 0) == 0 -> "Connect to Tailscale"
                else -> "No server found yet"
            }
            val subtitle = when {
                scan == null -> "Unable to check network state on this TV."
                scan.tailnetDomain == null && scan.peersScanned == 0 ->
                    "Connect Tailscale on this TV for automatic discovery, or enter your private WordPerch HTTPS address below."
                scan.servers.isEmpty() ->
                    "Checked ${scan.peersScanned} peers on ${scan.tailnetDomain ?: "your tailnet"}. Make sure your WordPerch 2.0 server is advertised with Tailscale Serve."
                else ->
                    "Found on ${scan.tailnetDomain ?: "your tailnet"}. Select a server to display its pairing QR code."
            }
            Text(
                headline,
                fontFamily = FontFamily.Serif,
                fontSize = 54.sp,
                lineHeight = 58.sp,
                color = CinemaInk,
            )
            Text(subtitle, fontSize = 20.sp, lineHeight = 28.sp, color = CinemaMuted)

            if (error.isNotEmpty()) {
                Text(error, fontSize = 18.sp, color = Color(0xfffca5a5))
            }

            val primaryColors = ButtonDefaults.colors(
                containerColor = CinemaInk,
                contentColor = CinemaBgTop,
                focusedContainerColor = Color.White,
                focusedContentColor = CinemaBgTop,
            )
            val secondaryColors = OutlinedButtonDefaults.colors(
                containerColor = CinemaCardBg,
                contentColor = CinemaInk,
                focusedContainerColor = CinemaInk,
                focusedContentColor = CinemaBgTop,
            )

            scan?.servers?.forEach { server ->
                val status = when {
                    server.incompatible -> "Update required"
                    server.libraryConfigured -> "Ready to pair"
                    else -> "Setup incomplete"
                }
                Button(onClick = { onSelect(server.baseUrl) }, colors = primaryColors) {
                    Text("${server.host}  ·  $status")
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(CinemaBorder),
            )

            Row(
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Button(onClick = { scanVersion++ }, colors = primaryColors) {
                    Text("Scan tailnet again")
                }
                OutlinedButton(onClick = { showManual = !showManual }, colors = secondaryColors) {
                    Text(if (showManual) "Hide address entry" else "Enter server address")
                }
                OutlinedButton(onClick = onOpenLegacy, colors = secondaryColors) {
                    Text("Legacy workspace")
                }
            }

            if (showManual) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth(0.75f)
                        .background(CinemaCardBg, RoundedCornerShape(20.dp))
                        .border(1.dp, CinemaBorder, RoundedCornerShape(20.dp))
                        .padding(24.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text(
                        "PRIVATE HTTPS ADDRESS",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = 1.8.sp,
                        color = CinemaAccent,
                    )
                    BasicTextField(
                        value = manualAddress,
                        onValueChange = { manualAddress = it },
                        singleLine = true,
                        textStyle = TextStyle(color = CinemaInk, fontSize = 20.sp),
                        cursorBrush = SolidColor(CinemaInk),
                        modifier = Modifier
                            .fillMaxWidth()
                            .border(1.dp, CinemaBorder, RoundedCornerShape(12.dp))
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
