package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

private val Accent = Color(0xFF3B82F6)
private val SurfaceCard = Color(0xFF1C1F24)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)
private val Up = Color(0xFF22C55E)
private val Down = Color(0xFFEF4444)

/** Widgets page — ports of web `src/widgets/` Crypto/Forex/Stock.
 *  Clock/time widgets (incl. countdown) live in the Clock suite.
 *  Cards show the top few rows; tapping opens a dialog with the full
 *  list (web DetailModal parity). */
@Composable
fun WidgetsScreen(vm: DeckViewModel) {
    var coins by remember { mutableStateOf<List<Coin>?>(null) }
    var forex by remember { mutableStateOf<Map<String, Double>?>(null) }
    var stocks by remember { mutableStateOf<List<Stock>?>(null) }
    var coinErr by remember { mutableStateOf<String?>(null) }
    var stockErr by remember { mutableStateOf<String?>(null) }
    var forexFailed by remember { mutableStateOf(false) }
    var detail by remember { mutableStateOf<MarketDetail?>(null) }

    LaunchedEffect(Unit) {
        while (isActive) {
            try {
                coins = MarketData.fetchCoins(20); coinErr = null
            } catch (_: Exception) { coinErr = "fetch failed"; coins = null }
            try {
                forex = MarketData.fetchVndRates(); forexFailed = false
            } catch (_: Exception) { forexFailed = true }
            try {
                stocks = MarketData.fetchStocks(); stockErr = null
            } catch (_: Exception) { stockErr = "fetch failed"; stocks = null }
            delay(60_000)
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("INFO", color = Accent, fontSize = 12.sp,
                fontWeight = FontWeight.Bold, letterSpacing = 2.sp)
        }
        MarketCard("Crypto", loading = coins == null, error = coinErr,
            onClick = { detail = MarketDetail.COINS }) {
            coins?.take(4)?.forEach { c ->
                MarketRow(c.symbol, MarketData.fmtPrice(c.price), c.change)
            }
        }
        MarketCard("Forex · VND", loading = forex == null,
            error = if (forexFailed) "rates unavailable" else null,
            onClick = { detail = MarketDetail.FOREX }) {
            MarketData.forexCodes.take(5).forEach { code ->
                ForexRow(code, forex?.get(code))
            }
        }
        MarketCard("Stocks · US", loading = stocks == null, error = stockErr,
            onClick = { detail = MarketDetail.STOCKS }) {
            stocks?.take(4)?.forEach { s ->
                MarketRow(s.symbol, MarketData.fmtStockPrice(s.price), s.change)
            }
        }
    }

    detail?.let { d ->
        MarketDetailDialog(d, coins, forex, stocks, onClose = { detail = null })
    }
}

private enum class MarketDetail { COINS, FOREX, STOCKS }

@Composable
private fun ForexRow(code: String, rate: Double?) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text("1 $code", color = Color.White, fontSize = 13.sp,
            fontFamily = FontFamily.Monospace)
        Text(
            rate?.let { "${MarketData.fmtVnd(it)} ₫" } ?: "–",
            color = Muted, fontSize = 13.sp,
            fontFamily = FontFamily.Monospace,
        )
    }
}

@Composable
private fun MarketRow(name: String, value: String, change: Double) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(name, color = Color.White, fontSize = 13.sp,
            fontFamily = FontFamily.Monospace)
        Row {
            Text(value, color = Muted, fontSize = 13.sp,
                fontFamily = FontFamily.Monospace)
            Text(String.format(java.util.Locale.US, " %+.2f%%", change),
                color = if (change >= 0) Up else Down,
                fontSize = 13.sp, fontFamily = FontFamily.Monospace)
        }
    }
}

@Composable
private fun MarketCard(
    title: String,
    loading: Boolean,
    error: String?,
    onClick: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(SurfaceCard).clickable(onClick = onClick)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(title, color = Muted, fontSize = 11.sp,
                fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp)
            Text("›", color = Faint, fontSize = 14.sp)
        }
        when {
            error != null -> Text(error, color = Faint, fontSize = 12.sp)
            loading -> Text("Loading…", color = Faint, fontSize = 12.sp)
            else -> Column(verticalArrangement = Arrangement.spacedBy(4.dp), content = content)
        }
    }
}

@Composable
private fun MarketDetailDialog(
    detail: MarketDetail,
    coins: List<Coin>?,
    forex: Map<String, Double>?,
    stocks: List<Stock>?,
    onClose: () -> Unit,
) {
    val title = when (detail) {
        MarketDetail.COINS -> "Crypto · top 20"
        MarketDetail.FOREX -> "Forex · VND"
        MarketDetail.STOCKS -> "Stocks · US"
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(title) },
        text = {
            Column(
                Modifier.fillMaxWidth()
                    .heightIn(max = 420.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                when (detail) {
                    MarketDetail.COINS -> coins?.forEach { c ->
                        DetailMarketRow("${c.name} · ${c.symbol}",
                            MarketData.fmtPrice(c.price), c.change)
                    }
                    MarketDetail.FOREX -> MarketData.forexCodes.forEach { code ->
                        Row(Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween) {
                            Text("1 $code", color = Color.White, fontSize = 13.sp,
                                fontFamily = FontFamily.Monospace)
                            Text(forex?.get(code)?.let { "${MarketData.fmtVnd(it)} ₫" } ?: "–",
                                color = Muted, fontSize = 13.sp,
                                fontFamily = FontFamily.Monospace)
                        }
                    }
                    MarketDetail.STOCKS -> stocks?.forEach { s ->
                        DetailMarketRow("${s.name} · ${s.symbol}",
                            MarketData.fmtStockPrice(s.price), s.change)
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Close") } },
    )
}

@Composable
private fun DetailMarketRow(label: String, value: String, change: Double) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label, color = Color.White, fontSize = 13.sp,
            fontFamily = FontFamily.Monospace, maxLines = 1)
        Row {
            Text(value, color = Muted, fontSize = 13.sp,
                fontFamily = FontFamily.Monospace)
            Text(String.format(java.util.Locale.US, " %+.2f%%", change),
                color = if (change >= 0) Up else Down,
                fontSize = 13.sp, fontFamily = FontFamily.Monospace)
        }
    }
}
