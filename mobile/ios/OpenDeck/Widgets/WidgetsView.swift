import SwiftUI

/// Widgets page — ports of web `src/widgets/` Crypto/Forex/Stock.
/// Clock/time widgets live in the Clock suite; countdown moved there too.
/// Cards show the top few rows; tapping opens a sheet with the full list
/// (web DetailModal parity).
struct WidgetsView: View {
    private enum Detail: String, Identifiable {
        case coins, forex, stocks
        var id: String { rawValue }
    }

    @State private var coins: [Coin]?
    @State private var forex: [String: Double]?
    @State private var stocks: [Stock]?
    @State private var coinErr: String?
    @State private var stockErr: String?
    @State private var forexFailed = false
    @State private var detail: Detail?

    var body: some View {
        ScrollView {
            VStack(spacing: DeckTheme.Spacing.md) {
                Text("INFO")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(DeckTheme.muted)
                    .tracking(1.5)
                    .frame(maxWidth: .infinity, alignment: .leading)
                marketCard(title: "Crypto", loading: coins == nil, error: coinErr, detail: .coins) {
                    ForEach(Array((coins ?? []).prefix(4)), id: \.symbol) { c in
                        marketRow(c.symbol, MarketData.fmtPrice(c.price), c.change)
                    }
                }
                marketCard(title: "Forex · VND", loading: forex == nil, error: forexFailed ? "rates unavailable" : nil, detail: .forex) {
                    ForEach(Array(MarketData.forexCodes.prefix(5)), id: \.self) { code in
                        forexRow(code)
                    }
                }
                marketCard(title: "Stocks · US", loading: stocks == nil, error: stockErr, detail: .stocks) {
                    ForEach(Array((stocks ?? []).prefix(4)), id: \.symbol) { s in
                        marketRow(s.symbol, MarketData.fmtStockPrice(s.price), s.change)
                    }
                }
            }
            .padding(DeckTheme.Spacing.lg)
        }
        .task { await poll() }
        .sheet(item: $detail) { d in
            detailSheet(d)
        }
    }

    private func forexRow(_ code: String) -> some View {
        HStack {
            Text("1 \(code)").foregroundStyle(.white)
            Spacer()
            Text(forex?[code].map { "\(MarketData.fmtVnd($0)) ₫" } ?? "–")
                .foregroundStyle(DeckTheme.muted)
        }
        .font(.callout.monospacedDigit())
    }

    private func marketRow(_ name: String, _ value: String, _ change: Double) -> some View {
        HStack {
            Text(name).foregroundStyle(.white)
            Spacer()
            Text(value).foregroundStyle(DeckTheme.muted)
            Text(String(format: "%+.2f%%", change))
                .foregroundStyle(change >= 0 ? Color.green : Color.red)
        }
        .font(.callout.monospacedDigit())
    }

    @ViewBuilder
    private func marketCard<Content: View>(
        title: String, loading: Bool, error: String?, detail: Detail,
        @ViewBuilder content: () -> Content,
    ) -> some View {
        Button { self.detail = detail } label: {
            VStack(alignment: .leading, spacing: DeckTheme.Spacing.sm) {
                HStack {
                    Text(title)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(DeckTheme.muted)
                        .tracking(1.5)
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.caption2)
                        .foregroundStyle(DeckTheme.faint)
                }
                if let error {
                    Text(error).font(.caption).foregroundStyle(DeckTheme.faint)
                } else if loading {
                    Text("Loading…").font(.caption).foregroundStyle(DeckTheme.faint)
                } else {
                    VStack(spacing: DeckTheme.Spacing.xs) { content() }
                }
            }
            .padding(DeckTheme.Spacing.md)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 12))
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func detailSheet(_ d: Detail) -> some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: DeckTheme.Spacing.sm) {
                    switch d {
                    case .coins:
                        ForEach(coins ?? [], id: \.symbol) { c in
                            detailRow(c.name, c.symbol, MarketData.fmtPrice(c.price), c.change)
                        }
                    case .forex:
                        ForEach(MarketData.forexCodes, id: \.self) { code in
                            HStack {
                                Text("1 \(code)").foregroundStyle(.white)
                                Spacer()
                                Text(forex?[code].map { "\(MarketData.fmtVnd($0)) ₫" } ?? "–")
                                    .foregroundStyle(DeckTheme.muted)
                            }
                            .font(.callout.monospacedDigit())
                        }
                    case .stocks:
                        ForEach(stocks ?? [], id: \.symbol) { s in
                            detailRow(s.name, s.symbol, MarketData.fmtStockPrice(s.price), s.change)
                        }
                    }
                }
                .padding(DeckTheme.Spacing.lg)
            }
            .navigationTitle(d == .coins ? "Crypto · top 20" : d == .stocks ? "Stocks · US" : "Forex · VND")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { detail = nil }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func detailRow(_ name: String, _ symbol: String, _ value: String, _ change: Double) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 1) {
                Text(name).font(.callout)
                Text(symbol).font(.caption2).foregroundStyle(DeckTheme.faint)
            }
            Spacer()
            Text(value).foregroundStyle(DeckTheme.muted)
            Text(String(format: "%+.2f%%", change))
                .foregroundStyle(change >= 0 ? Color.green : Color.red)
        }
        .font(.callout.monospacedDigit())
    }

    private func poll() async {
        while !Task.isCancelled {
            do {
                coins = try await MarketData.fetchCoins(limit: 20)
                coinErr = nil
            } catch { coinErr = "fetch failed"; coins = nil }
            do {
                forex = try await MarketData.fetchVndRates()
                forexFailed = false
            } catch { forexFailed = true }
            do {
                stocks = try await MarketData.fetchStocks()
                stockErr = nil
            } catch { stockErr = "fetch failed"; stocks = nil }
            try? await Task.sleep(for: .seconds(60))
        }
    }
}
