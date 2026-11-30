package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val Muted = Color(0xFF8A919C)
private val SurfaceCard = Color(0xFF1C1F24)

/** DNS lookup page — split out of `IPScreen` into its own pager page
 *  (web `DnsView` / iOS `DnsView` parity). */
@Composable
fun DNSScreen() {
    val scope = rememberCoroutineScope()
    var dnsState by remember { mutableStateOf<DNSState>(DNSState.Idle) }
    var domain by remember { mutableStateOf("") }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Surface(color = SurfaceCard, shape = MaterialTheme.shapes.medium) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("DNS LOOKUP", fontSize = 10.sp, color = Muted, letterSpacing = 1.5.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = domain,
                        onValueChange = { domain = it },
                        placeholder = { Text("domain.com") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                        modifier = Modifier.weight(1f),
                    )
                    Button(
                        onClick = {
                            val d = domain.trim()
                            if (d.isEmpty()) return@Button
                            dnsState = DNSState.Loading
                            scope.launch {
                                dnsState = withContext(Dispatchers.IO) {
                                    try {
                                        DNSState.Loaded(IPLookupService.lookupDNS(d))
                                    } catch (e: Exception) {
                                        DNSState.Failed(e.message ?: "DNS lookup failed")
                                    }
                                }
                            }
                        },
                        enabled = domain.isNotBlank(),
                    ) { Text("Look up") }
                }
                when (val d = dnsState) {
                    DNSState.Idle -> {}
                    DNSState.Loading -> CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                    is DNSState.Loaded -> Text(d.response.answersText, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                    is DNSState.Failed -> Text(d.message, fontSize = 12.sp, color = Color(0xFFEF4444))
                }
            }
        }
    }
}

internal sealed interface DNSState {
    data object Idle : DNSState
    data object Loading : DNSState
    data class Loaded(val response: DNSResponse) : DNSState
    data class Failed(val message: String) : DNSState
}
