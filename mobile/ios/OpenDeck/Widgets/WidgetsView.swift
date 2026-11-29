import SwiftUI

/// Widgets page — ports of web `src/widgets/` Countdown/Crypto/Forex/Stock.
/// Date/time/weather/timer/stopwatch already live in the Clock suite.
struct WidgetsView: View {
    @State private var coins: [Coin]?
    @State private var forex: [String: Double]?
    @State private var stocks: [Stock]?
    @State private var coinErr: String?
    @State private var stockErr: String?
    @State private var forexFailed = false

    var body: some View {
        ScrollView {
            VStack(spacing: DeckTheme.Spacing.md) {
                Text("INFO")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(DeckTheme.muted)
                    .tracking(1.5)
                    .frame(maxWidth: .infinity, alignment: .leading)
                CountdownCard()
                marketCard(title: "Crypto", loading: coins == nil, error: coinErr) {
                    ForEach(coins ?? [], id: \.symbol) { c in
                        marketRow(c.symbol, MarketData.fmtPrice(c.price), c.change)
                    }
                }
                marketCard(title: "Forex · VND", loading: forex == nil, error: forexFailed ? "rates unavailable" : nil) {
                    ForEach(MarketData.forexCodes, id: \.self) { code in
                        HStack {
                            Text("1 \(code)").foregroundStyle(.white)
                            Spacer()
                            Text(forex?[code].map { "\(MarketData.fmtVnd($0)) ₫" } ?? "–")
                                .foregroundStyle(DeckTheme.muted)
                        }
                        .font(.callout.monospacedDigit())
                    }
                }
                marketCard(title: "Stocks · US", loading: stocks == nil, error: stockErr) {
                    ForEach(stocks ?? [], id: \.symbol) { s in
                        marketRow(s.symbol, MarketData.fmtStockPrice(s.price), s.change)
                    }
                }
            }
            .padding(DeckTheme.Spacing.lg)
        }
        .task { await poll() }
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
        title: String, loading: Bool, error: String?, @ViewBuilder content: () -> Content,
    ) -> some View {
        VStack(alignment: .leading, spacing: DeckTheme.Spacing.sm) {
            Text(title)
                .font(.caption.weight(.semibold))
                .foregroundStyle(DeckTheme.muted)
                .tracking(1.5)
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

    private func poll() async {
        while !Task.isCancelled {
            do {
                coins = try await MarketData.fetchCoins()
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

/// Countdown card — persisted target date (web `useLocalStorage`
/// `opendeck.countdown` parity via `@AppStorage`).
private struct CountdownCard: View {
    @AppStorage("opendeck.countdown") private var targetISO: String?
    @State private var editing = false
    @State private var draft = Date()
    private let iso = ISO8601DateFormatter()

    var body: some View {
        VStack(alignment: .leading, spacing: DeckTheme.Spacing.sm) {
            HStack {
                Text("COUNTDOWN")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(DeckTheme.muted)
                    .tracking(1.5)
                Spacer()
                Button { openEditor() } label: {
                    Image(systemName: "pencil")
                        .font(.caption)
                        .foregroundStyle(DeckTheme.accent)
                }
                .buttonStyle(.plain)
            }
            if let target = targetISO.flatMap({ iso.date(from: $0) }) {
                TimelineView(.periodic(from: .now, by: 1)) { ctx in
                    let now = ctx.date
                    let p = Calendar.current.dateComponents(
                        [.year, .month, .day, .hour, .minute, .second],
                        from: min(now, target), to: max(now, target))
                    let warn = target.timeIntervalSince(now) < 24 * 3600
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(pad(p.year))Y \(pad(p.month))M \(pad(p.day))D")
                        Text("\(pad(p.hour))h \(pad(p.minute))m \(pad(p.second))s")
                    }
                    .font(.callout.monospacedDigit().weight(.medium))
                    .foregroundStyle(warn ? Color.orange : .white)
                }
                Text("\(target.timeIntervalSince(Date()) >= 0 ? "until" : "elapsed since") \(stamp(target))")
                    .font(.caption)
                    .foregroundStyle(DeckTheme.faint)
            } else {
                Text("--.--.--")
                    .font(.callout.monospacedDigit())
                    .foregroundStyle(DeckTheme.faint)
                Text("tap to set a date")
                    .font(.caption)
                    .foregroundStyle(DeckTheme.faint)
            }
        }
        .padding(DeckTheme.Spacing.md)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 12))
        .sheet(isPresented: $editing) {
            VStack(spacing: DeckTheme.Spacing.lg) {
                DatePicker("Target", selection: $draft)
                HStack {
                    if targetISO != nil {
                        Button("Clear", role: .destructive) {
                            targetISO = nil
                            editing = false
                        }
                    }
                    Spacer()
                    Button("Set") {
                        targetISO = iso.string(from: draft)
                        editing = false
                    }
                    .fontWeight(.semibold)
                }
            }
            .padding(DeckTheme.Spacing.lg)
            .presentationDetents([.height(280)])
        }
    }

    private func openEditor() {
        draft = targetISO.flatMap { iso.date(from: $0) } ?? Date().addingTimeInterval(86400)
        editing = true
    }

    private func pad(_ v: Int?) -> String {
        String(format: "%02d", v ?? 0)
    }

    private func stamp(_ d: Date) -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyy.MM.dd HH.mm.ss"
        return f.string(from: d)
    }
}
