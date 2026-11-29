package com.opendeck.app

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

private val Accent = Color(0xFF3B82F6)
private val SurfaceCard = Color(0xFF1C1F24)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)
private val Up = Color(0xFF22C55E)
private val Down = Color(0xFFEF4444)
private val Warn = Color(0xFFF59E0B)

/** Widgets page — ports of web `src/widgets/` Countdown/Crypto/Forex/Stock.
 *  Date/time/weather/timer/stopwatch already live in the Clock suite. */
@Composable
fun WidgetsScreen(vm: DeckViewModel) {
    var coins by remember { mutableStateOf<List<Coin>?>(null) }
    var forex by remember { mutableStateOf<Map<String, Double>?>(null) }
    var stocks by remember { mutableStateOf<List<Stock>?>(null) }
    var coinErr by remember { mutableStateOf<String?>(null) }
    var stockErr by remember { mutableStateOf<String?>(null) }
    var forexFailed by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        while (isActive) {
            try {
                coins = MarketData.fetchCoins(); coinErr = null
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
        CountdownCard()
        MarketCard("Crypto", loading = coins == null, error = coinErr) {
            coins?.forEach { c ->
                MarketRow(c.symbol, MarketData.fmtPrice(c.price), c.change)
            }
        }
        MarketCard("Forex · VND", loading = forex == null,
            error = if (forexFailed) "rates unavailable" else null) {
            MarketData.forexCodes.forEach { code ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("1 $code", color = Color.White, fontSize = 13.sp,
                        fontFamily = FontFamily.Monospace)
                    Text(
                        forex?.get(code)?.let { "${MarketData.fmtVnd(it)} ₫" } ?: "–",
                        color = Muted, fontSize = 13.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }
            }
        }
        MarketCard("Stocks · US", loading = stocks == null, error = stockErr) {
            stocks?.forEach { s ->
                MarketRow(s.symbol, MarketData.fmtStockPrice(s.price), s.change)
            }
        }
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
            Text(String.format(Locale.US, " %+.2f%%", change),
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
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(SurfaceCard).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(title, color = Muted, fontSize = 11.sp,
            fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp)
        when {
            error != null -> Text(error, color = Faint, fontSize = 12.sp)
            loading -> Text("Loading…", color = Faint, fontSize = 12.sp)
            else -> Column(verticalArrangement = Arrangement.spacedBy(4.dp), content = content)
        }
    }
}

/** Countdown card — target persisted in SharedPreferences
 *  (`opendeck.countdown`, web `useLocalStorage` parity). */
@Composable
private fun CountdownCard() {
    val context = LocalContext.current
    val prefs = remember { context.getSharedPreferences("opendeck_widgets", 0) }
    var targetMs by remember { mutableStateOf(prefs.getLong("countdown", 0L)) }
    var nowMs by remember { mutableStateOf(System.currentTimeMillis()) }
    var showDate by remember { mutableStateOf(false) }
    var showTime by remember { mutableStateOf(false) }
    var picked by remember { mutableStateOf(Calendar.getInstance()) }

    LaunchedEffect(Unit) {
        while (isActive) {
            nowMs = System.currentTimeMillis()
            delay(1000)
        }
    }

    fun persist(cal: Calendar) {
        val ms = cal.timeInMillis
        prefs.edit().putLong("countdown", ms).apply()
        targetMs = ms
    }

    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(SurfaceCard).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("COUNTDOWN", color = Muted, fontSize = 11.sp,
                fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp)
            Text(
                "✎",
                color = Accent,
                fontSize = 13.sp,
                modifier = Modifier.clickable {
                    picked.timeInMillis = if (targetMs > 0) targetMs
                    else System.currentTimeMillis() + 86_400_000
                    showDate = true
                },
            )
        }
        if (targetMs > 0) {
            val target = Date(targetMs)
            val diff = targetMs - nowMs
            // Calendar-aware y/mo/d/h/mi/s breakdown (web `calParts` port).
            val later = Calendar.getInstance().apply {
                timeInMillis = if (diff >= 0) targetMs else nowMs
            }
            val earlier = Calendar.getInstance().apply {
                timeInMillis = if (diff >= 0) nowMs else targetMs
            }
            var s = later[Calendar.SECOND] - earlier[Calendar.SECOND]
            var mi = later[Calendar.MINUTE] - earlier[Calendar.MINUTE]
            var h = later[Calendar.HOUR_OF_DAY] - earlier[Calendar.HOUR_OF_DAY]
            var d = later[Calendar.DAY_OF_MONTH] - earlier[Calendar.DAY_OF_MONTH]
            var mo = later[Calendar.MONTH] - earlier[Calendar.MONTH]
            var y = later[Calendar.YEAR] - earlier[Calendar.YEAR]
            if (s < 0) { s += 60; mi-- }
            if (mi < 0) { mi += 60; h-- }
            if (h < 0) { h += 24; d-- }
            if (d < 0) {
                mo--
                // JS `new Date(later.y, later.m, 0).getDate()` — last day of
                // the month before `later`'s month.
                val dim = Calendar.getInstance().apply {
                    set(later[Calendar.YEAR], later[Calendar.MONTH], 1)
                    add(Calendar.DAY_OF_MONTH, -1)
                }.get(Calendar.DAY_OF_MONTH)
                d += dim
            }
            if (mo < 0) { y--; mo += 12 }
            val warn = diff in 0 until 86_400_000
            Column {
                Text(
                    "${"%02d".format(y)}Y ${"%02d".format(mo)}M ${"%02d".format(d)}D",
                    color = if (warn) Warn else Color.White,
                    fontSize = 15.sp, fontFamily = FontFamily.Monospace,
                )
                Text(
                    "${"%02d".format(h)}h ${"%02d".format(mi)}m ${"%02d".format(s)}s",
                    color = if (warn) Warn else Color.White,
                    fontSize = 15.sp, fontFamily = FontFamily.Monospace,
                )
            }
            val fmt = SimpleDateFormat("yyyy.MM.dd HH.mm.ss", Locale.US)
            Text(
                "${if (diff >= 0) "until" else "elapsed since"} ${fmt.format(target)}",
                color = Faint, fontSize = 11.sp,
            )
        } else {
            Text("--.--.--", color = Faint, fontSize = 13.sp,
                fontFamily = FontFamily.Monospace)
            Text("tap ✎ to set a date", color = Faint, fontSize = 11.sp)
        }
    }

    if (showDate) {
        DatePickerDialog(
            context,
            { _, y, m, d ->
                picked.set(y, m, d)
                showDate = false
                showTime = true
            },
            picked.get(Calendar.YEAR), picked.get(Calendar.MONTH), picked.get(Calendar.DAY_OF_MONTH),
        ).show()
    }
    if (showTime) {
        TimePickerDialog(
            context,
            { _, h, m ->
                picked.set(Calendar.HOUR_OF_DAY, h)
                picked.set(Calendar.MINUTE, m)
                persist(picked)
                showTime = false
            },
            picked.get(Calendar.HOUR_OF_DAY), picked.get(Calendar.MINUTE), true,
        ).show()
    }
}
