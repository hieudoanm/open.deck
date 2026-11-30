package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val SurfaceCard = Color(0xFF1C1F24)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)

/** IP info page — public IP details. DNS lookup lives on its own page
 *  (`DNSScreen`), web `DnsView` parity. */
@Composable
fun IPScreen() {
    var state by remember { mutableStateOf<IPState>(IPState.Idle) }

    LaunchedEffect(Unit) {
        state = IPState.Loading
        state = withContext(Dispatchers.IO) {
            try {
                IPState.Loaded(IPLookupService.lookupIP())
            } catch (e: Exception) {
                IPState.Failed(e.message ?: "IP lookup failed")
            }
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Surface(color = SurfaceCard, shape = MaterialTheme.shapes.medium) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("MY IP", fontSize = 10.sp, color = Muted, letterSpacing = 1.5.sp)
                when (val s = state) {
                    IPState.Idle, IPState.Loading -> {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                            Spacer(Modifier.width(8.dp))
                            Text("Looking up your IP…", fontSize = 12.sp, color = Muted)
                        }
                    }
                    is IPState.Failed -> {
                        Text(s.message, color = Color(0xFFEF4444), fontSize = 13.sp)
                    }
                    is IPState.Loaded -> InfoRows(s.info, IPLookupService.detectVPN(s.info.org))
                }
            }
        }
    }
}

internal sealed interface IPState {
    data object Idle : IPState
    data object Loading : IPState
    data class Loaded(val info: IPInfo) : IPState
    data class Failed(val message: String) : IPState
}

@Composable
private fun InfoRows(info: IPInfo, vpn: Boolean) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        InfoRow("IP", info.ip)
        InfoRow("Version", info.version)
        info.org?.let { InfoRow("Org / ASN", it) }
        info.city?.let {
            InfoRow("Location", listOfNotNull(it, info.region).joinToString(", "))
        }
        info.countryName?.let {
            InfoRow("Country", it + (info.countryCode?.let { c -> " ($c)" } ?: ""))
        }
        info.coordinatesText?.let { InfoRow("Coordinates", it) }
        info.timezone?.let { InfoRow("Timezone", it) }
        if (vpn) Text("VPN / hosting provider detected", fontSize = 11.sp, color = Color(0xFFF59E0B))
        Text("via ${info.provider}", fontSize = 9.sp, color = Faint)
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row {
        Text(label, fontSize = 11.sp, color = Muted, modifier = Modifier.width(90.dp))
        Text(value, fontSize = 11.sp)
    }
}
