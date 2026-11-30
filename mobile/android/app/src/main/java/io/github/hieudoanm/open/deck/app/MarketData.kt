package io.github.hieudoanm.open.deck.app

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.util.concurrent.TimeUnit
import kotlin.math.*

/** Market-data models — web `src/lib/crypto.ts` / `stocks.ts` parity. */
data class Coin(val symbol: String, val name: String, val price: Double, val change: Double)
data class Stock(val symbol: String, val name: String, val price: Double, val change: Double)

/** Market-data fetchers for the Widgets page — ports of web `src/lib/`
 *  crypto.ts, forex.ts, stocks.ts (same endpoints, same cache windows). */
object MarketData {
    private val client = OkHttpClient.Builder()
        .connectTimeout(8, TimeUnit.SECONDS)
        .readTimeout(8, TimeUnit.SECONDS)
        .build()

    private fun get(url: String): String {
        client.newCall(Request.Builder().url(url).build()).execute().use { resp ->
            if (!resp.isSuccessful) throw java.io.IOException("HTTP ${resp.code}")
            return resp.body!!.string()
        }
    }

    // ---- Crypto (CoinGecko, keyless) ----

    private var coinCache: Pair<Long, List<Coin>>? = null

    suspend fun fetchCoins(limit: Int = 8): List<Coin> = withContext(Dispatchers.IO) {
        coinCache?.let { if (System.currentTimeMillis() - it.first < 60_000) return@withContext it.second }
        val url = "https://api.coingecko.com/api/v3/coins/markets" +
            "?vs_currency=usd&order=market_cap_desc&per_page=$limit&page=1" +
            "&sparkline=false&price_change_percentage=24h"
        val rows = org.json.JSONArray(get(url))
        val coins = (0 until rows.length()).map { i ->
            val c = rows.getJSONObject(i)
            Coin(
                symbol = c.getString("symbol").uppercase(),
                name = c.getString("name"),
                price = c.getDouble("current_price"),
                change = c.optDouble("price_change_percentage_24h", 0.0),
            )
        }
        if (coins.isEmpty()) throw java.io.IOException("no coins")
        coinCache = System.currentTimeMillis() to coins
        coins
    }

    fun fmtPrice(p: Double): String = when {
        p >= 1000 -> "$" + String.format(java.util.Locale.US, "%,.0f", p)
        p >= 1 -> "$" + String.format(java.util.Locale.US, "%,.2f", p)
        else -> "$" + String.format(java.util.Locale.US, "%.4g", p)
    }

    // ---- Forex (open.er-api.com, VND base) ----

    val forexCodes = listOf(
        "USD", "EUR", "JPY", "GBP", "CNY", "KRW", "SGD",
        "THB", "AUD", "CAD", "CHF", "RUB",
    )

    private var forexCache: Pair<Long, Map<String, Double>>? = null

    /** `code -> VND per 1 unit of code`. */
    suspend fun fetchVndRates(): Map<String, Double> = withContext(Dispatchers.IO) {
        forexCache?.let {
            if (System.currentTimeMillis() - it.first < 30 * 60_000) return@withContext it.second
        }
        val j = JSONObject(get("https://open.er-api.com/v6/latest/VND"))
        if (j.optString("result") != "success") throw java.io.IOException("bad er-api payload")
        val raw = j.getJSONObject("rates")
        val out = LinkedHashMap<String, Double>()
        for (code in forexCodes) {
            val perVnd = raw.optDouble(code, 0.0)
            if (perVnd > 0) out[code] = 1.0 / perVnd
        }
        forexCache = System.currentTimeMillis() to out
        out
    }

    fun fmtVnd(v: Double): String {
        val digits = if (v >= 1000) 0 else if (v >= 10) 1 else 3
        return String.format(java.util.Locale.US, "%,.${digits}f", v)
    }

    // ---- Stocks (CNBC public quote endpoint) ----

    private var stockCache: Pair<Long, List<Stock>>? = null

    suspend fun fetchStocks(): List<Stock> = withContext(Dispatchers.IO) {
        stockCache?.let { if (System.currentTimeMillis() - it.first < 5 * 60_000) return@withContext it.second }
        val tickers = listOf("AAPL", "MSFT", "NVDA", "AMZN", "GOOGL", "META", "TSLA", "JPM")
        val url = "https://quote.cnbc.com/quote-html-webservice/restQuote/symbolType/symbol" +
            "?symbols=${tickers.joinToString("|")}" +
            "&requestMethod=itv&noform=1&partnerId=2&fund=1&exthrs=1&output=json"
        val j = JSONObject(get(url))
        val rows = j.optJSONObject("FormattedQuoteResult")
            ?.optJSONArray("FormattedQuote") ?: org.json.JSONArray()
        val stocks = (0 until rows.length()).mapNotNull { i ->
            val q = rows.getJSONObject(i)
            val price = q.optString("last").toDoubleOrNull() ?: return@mapNotNull null
            Stock(
                symbol = q.optString("symbol"),
                name = q.optString("shortName").ifEmpty { q.optString("symbol") },
                price = price,
                change = q.optString("change_pct").replace("%", "").toDoubleOrNull() ?: 0.0,
            )
        }
        if (stocks.isEmpty()) throw java.io.IOException("no quotes")
        stockCache = System.currentTimeMillis() to stocks
        stocks
    }

    fun fmtStockPrice(p: Double): String =
        "$" + String.format(java.util.Locale.US, "%,.2f", p)
}
