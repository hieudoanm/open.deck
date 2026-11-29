import Foundation

/// Market-data fetchers for the Widgets page — ports of web `src/lib/`
/// crypto.ts, forex.ts, stocks.ts (same endpoints, same cache windows).

struct Coin {
    let symbol: String
    let name: String
    let price: Double
    let change: Double // 24h %
}

struct Stock {
    let symbol: String
    let name: String
    let price: Double
    let change: Double // day %
}

enum MarketData {
    // MARK: - Crypto (CoinGecko, keyless)

    private struct MarketRow: Decodable {
        let symbol: String
        let name: String
        let current_price: Double
        let price_change_percentage_24h: Double?
    }

    private static var coinCache: (at: Date, coins: [Coin])?

    static func fetchCoins(limit: Int = 8) async throws -> [Coin] {
        if let c = coinCache, Date().timeIntervalSince(c.at) < 60 { return c.coins }
        var comps = URLComponents(string: "https://api.coingecko.com/api/v3/coins/markets")!
        comps.queryItems = [
            URLQueryItem(name: "vs_currency", value: "usd"),
            URLQueryItem(name: "order", value: "market_cap_desc"),
            URLQueryItem(name: "per_page", value: String(limit)),
            URLQueryItem(name: "page", value: "1"),
            URLQueryItem(name: "sparkline", value: "false"),
            URLQueryItem(name: "price_change_percentage", value: "24h"),
        ]
        let (data, resp) = try await URLSession.shared.data(from: comps.url!)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        let rows = try JSONDecoder().decode([MarketRow].self, from: data)
        let coins = rows.map {
            Coin(symbol: $0.symbol.uppercased(), name: $0.name,
                 price: $0.current_price, change: $0.price_change_percentage_24h ?? 0)
        }
        guard !coins.isEmpty else { throw URLError(.cannotParseResponse) }
        coinCache = (Date(), coins)
        return coins
    }

    static func fmtPrice(_ p: Double) -> String {
        if p >= 1000 { return "$" + p.formatted(.number.precision(.fractionLength(0))) }
        if p >= 1 { return "$" + p.formatted(.number.precision(.fractionLength(0...2))) }
        return "$" + String(format: "%.4g", p)
    }

    // MARK: - Forex (open.er-api.com, VND base)

    static let forexCodes = [
        "USD", "EUR", "JPY", "GBP", "CNY", "KRW", "SGD",
        "THB", "AUD", "CAD", "CHF", "RUB",
    ]

    private struct ForexPayload: Decodable {
        let result: String?
        let rates: [String: Double]?
    }

    private static var forexCache: (at: Date, rates: [String: Double])?

    /// `code -> VND per 1 unit of code`.
    static func fetchVndRates() async throws -> [String: Double] {
        if let c = forexCache, Date().timeIntervalSince(c.at) < 30 * 60 { return c.rates }
        let (data, resp) = try await URLSession.shared.data(
            from: URL(string: "https://open.er-api.com/v6/latest/VND")!)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        let j = try JSONDecoder().decode(ForexPayload.self, from: data)
        guard j.result == "success", let raw = j.rates else { throw URLError(.badServerResponse) }
        var out: [String: Double] = [:]
        for code in forexCodes {
            if let perVnd = raw[code], perVnd > 0 { out[code] = 1 / perVnd }
        }
        forexCache = (Date(), out)
        return out
    }

    static func fmtVnd(_ v: Double) -> String {
        let digits = v >= 1000 ? 0 : v >= 10 ? 1 : 3
        return v.formatted(.number.precision(.fractionLength(0...digits)))
    }

    // MARK: - Stocks (CNBC public quote endpoint)

    private static var stockCache: (at: Date, stocks: [Stock])?

    static func fetchStocks() async throws -> [Stock] {
        if let c = stockCache, Date().timeIntervalSince(c.at) < 5 * 60 { return c.stocks }
        let tickers = ["AAPL", "MSFT", "NVDA", "AMZN", "GOOGL", "META", "TSLA", "JPM"]
        let url = "https://quote.cnbc.com/quote-html-webservice/restQuote/symbolType/symbol"
            + "?symbols=\(tickers.joined(separator: "|"))"
            + "&requestMethod=itv&noform=1&partnerId=2&fund=1&exthrs=1&output=json"
        let (data, resp) = try await URLSession.shared.data(from: URL(string: url)!)
        guard let http = resp as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            throw URLError(.badServerResponse)
        }
        let json = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        let rows = (json?["FormattedQuoteResult"] as? [String: Any])?["FormattedQuote"] as? [[String: Any]] ?? []
        let stocks = rows.compactMap { q -> Stock? in
            guard let price = Double(q["last"] as? String ?? "") else { return nil }
            return Stock(
                symbol: q["symbol"] as? String ?? "",
                name: q["shortName"] as? String ?? (q["symbol"] as? String ?? ""),
                price: price,
                change: Double((q["change_pct"] as? String ?? "").replacingOccurrences(of: "%", with: "")) ?? 0,
            )
        }
        guard !stocks.isEmpty else { throw URLError(.cannotParseResponse) }
        stockCache = (Date(), stocks)
        return stocks
    }

    static func fmtStockPrice(_ p: Double) -> String {
        "$" + p.formatted(.number.precision(.fractionLength(0...2)))
    }
}
