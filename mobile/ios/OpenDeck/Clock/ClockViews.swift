import SwiftUI

// Clock page — widget grid parity with the web `ClockPage`: date/time,
// countdown, timer and stopwatch cards plus a quarter-width full-height
// Pomodoro column. Tapping the Time card opens the watchface sheet.

struct ClockView: View {
    @StateObject private var timer = TimerViewModel()
    @StateObject private var stopwatch = StopwatchViewModel()
    @StateObject private var pomodoro = PomodoroViewModel()
    @State private var showWatchface = false

    var body: some View {
        GeometryReader { geo in
            HStack(alignment: .top, spacing: DeckTheme.Spacing.md) {
                LazyVGrid(
                    columns: Array(repeating: GridItem(.flexible(), spacing: DeckTheme.Spacing.md), count: 3),
                    spacing: DeckTheme.Spacing.md
                ) {
                    DateCard()
                    TimeCard { showWatchface = true }
                    CountdownCard()
                    TimerCard(viewModel: timer)
                    StopwatchCard(viewModel: stopwatch)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                PomodoroCard(viewModel: pomodoro)
                    .frame(width: geo.size.width * 0.25 - DeckTheme.Spacing.md * 0.75)
            }
        }
        .padding(DeckTheme.Spacing.xl)
        .sheet(isPresented: $showWatchface) {
            WatchfaceSheet()
        }
    }
}

// MARK: - World Clock page

/// World clock as its own pager page — owns its view model so the 1s tick
/// and Open-Meteo refresh only run while this page is on screen.
struct WorldClockPage: View {
    @StateObject private var viewModel = WorldClockViewModel()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Label("World Clock", systemImage: "globe")
                .font(.headline)
                .padding(.bottom, DeckTheme.Spacing.md)
            WorldClockView(viewModel: viewModel)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(DeckTheme.Spacing.xl)
    }
}

// MARK: - Cards

private struct DateCard: View {
    var body: some View {
        DeckCard(title: "Date") {
            TimelineView(.periodic(from: .now, by: 60)) { ctx in
                VStack(alignment: .leading, spacing: 2) {
                    Text(ctx.date.formatted(.dateTime.month(.abbreviated).day()))
                        .font(.title3.weight(.bold))
                    Text(
                        "\(ctx.date.formatted(.dateTime.weekday(.wide))) · \(ctx.date.formatted(.dateTime.year()))"
                    )
                    .font(.caption)
                    .foregroundStyle(DeckTheme.muted)
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .topLeading)
    }
}

private struct TimeCard: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            DeckCard(title: "Time") { TimeCardContent() }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .buttonStyle(.plain)
    }
}

private struct TimeCardContent: View {
    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { ctx in
            VStack(alignment: .leading, spacing: 2) {
                Text(ctx.date.formatted(.dateTime.hour().minute()))
                    .font(.system(.title2, design: .monospaced))
                    .monospacedDigit()
                Text("\(String(format: "%02d", Calendar.current.component(.second, from: ctx.date))) · \(TimeZone.current.identifier)")
                    .font(.caption2)
                    .foregroundStyle(DeckTheme.muted)
                    .lineLimit(1)
            }
        }
    }
}

/// Countdown card — target persisted via `@AppStorage` `opendeck.countdown`
/// (web CountdownWidget parity).
private struct CountdownCard: View {
    @AppStorage("opendeck.countdown") private var targetISO: String?
    @State private var editing = false
    @State private var draft = Date()
    private let iso = ISO8601DateFormatter()

    var body: some View {
        DeckCard(title: "Countdown") {
            CapsuleBadge(
                text: targetISO == nil ? "not set" : "countdown",
                font: .system(.caption2, design: .monospaced),
                tint: DeckTheme.accent,
                labelColor: .secondary
            )

            if let target = targetISO.flatMap({ iso.date(from: $0) }) {
                TimelineView(.periodic(from: .now, by: 1)) { ctx in
                    let now = ctx.date
                    let p = Calendar.current.dateComponents(
                        [.year, .month, .day, .hour, .minute, .second],
                        from: min(now, target), to: max(now, target))
                    let warn = target.timeIntervalSince(now) < 24 * 3600
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(pad(p.year))Y \(pad(p.month))M \(pad(p.day))D")
                            .font(.system(.callout, design: .monospaced))
                        Text("\(pad(p.hour))h \(pad(p.minute))m \(pad(p.second))s")
                            .font(.system(.caption, design: .monospaced))
                    }
                    .monospacedDigit()
                    .foregroundStyle(warn ? Color.orange : .white)
                }
                HStack(spacing: DeckTheme.Spacing.sm) {
                    if targetISO != nil {
                        CircleIconButton(systemImage: "xmark", size: 26, color: .gray) {
                            targetISO = nil
                        }
                    }
                    CircleIconButton(systemImage: "calendar", size: 26, color: DeckTheme.accent) {
                        openEditor()
                    }
                }
            } else {
                Text("--.--.--")
                    .font(.system(.title3, design: .monospaced))
                    .foregroundStyle(DeckTheme.faint)
                CircleIconButton(systemImage: "calendar", size: 26, color: DeckTheme.accent) {
                    openEditor()
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .topLeading)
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
}

private struct TimerCard: View {
    @ObservedObject var viewModel: TimerViewModel

    var body: some View {
        DeckCard(title: "Timer") {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: DeckTheme.Spacing.xs) {
                    ForEach(TimerViewModel.presets) { preset in
                        ChipButton(
                            title: preset.label,
                            isSelected: viewModel.selectedPreset == preset
                        ) {
                            viewModel.applyPreset(preset)
                        }
                    }
                }
            }
            Text(viewModel.timeText)
                .font(.system(.title3, design: .monospaced))
                .monospacedDigit()
            HStack(spacing: DeckTheme.Spacing.lg) {
                CircleIconButton(systemImage: "arrow.counterclockwise", size: 30, color: .gray) {
                    viewModel.reset()
                }
                CircleIconButton(
                    systemImage: viewModel.isRunning ? "pause.fill" : "play.fill",
                    size: 40,
                    color: viewModel.isRunning ? .red : DeckTheme.accent
                ) {
                    viewModel.toggleRunning()
                }
            }
        }
        .frame(maxHeight: .infinity, alignment: .topLeading)
    }
}

private struct StopwatchCard: View {
    @ObservedObject var viewModel: StopwatchViewModel

    var body: some View {
        DeckCard(title: "Stopwatch") {
            Text(viewModel.timeText)
                .font(.system(.title3, design: .monospaced))
                .monospacedDigit()
            HStack(spacing: DeckTheme.Spacing.lg) {
                CircleIconButton(
                    systemImage: viewModel.isRunning ? "pause.fill" : "play.fill",
                    size: 40,
                    color: viewModel.isRunning ? .red : DeckTheme.accent
                ) {
                    if viewModel.isRunning { viewModel.stop() } else { viewModel.start() }
                }
                CircleIconButton(systemImage: "arrow.counterclockwise", size: 30, color: .gray) {
                    viewModel.reset()
                }
                .disabled(!viewModel.canReset)
                .opacity(viewModel.canReset ? 1 : 0.4)
            }
        }
        .frame(maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Pomodoro — quarter-width full-height column (web `PomodoroWidget`
/// `w-1/4 h-full` parity).
private struct PomodoroCard: View {
    @ObservedObject var viewModel: PomodoroViewModel

    var body: some View {
        DeckCard(title: "Pomodoro") {
            VStack(spacing: DeckTheme.Spacing.sm) {
                CapsuleBadge(
                    text: "\(viewModel.phase.title) · \(viewModel.round)",
                    font: .system(.caption2, design: .monospaced),
                    tint: viewModel.phase == .work ? DeckTheme.accent : .green,
                    labelColor: .secondary
                )
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: DeckTheme.Spacing.xs) {
                        ForEach(PomodoroViewModel.presets) { preset in
                            ChipButton(
                                title: preset.label,
                                isSelected: viewModel.selectedPreset == preset
                            ) {
                                viewModel.applyPreset(preset)
                            }
                        }
                    }
                }
                Spacer(minLength: 0)
                ClockRing(size: 120, progress: viewModel.progress, color: faceColor) {
                    Text(viewModel.timeText)
                        .font(.system(.title3, design: .monospaced))
                        .monospacedDigit()
                }
                HStack(spacing: DeckTheme.Spacing.md) {
                    CircleIconButton(systemImage: "arrow.counterclockwise", size: 30, color: .gray) {
                        viewModel.reset()
                    }
                    CircleIconButton(
                        systemImage: viewModel.isRunning ? "pause.fill" : "play.fill",
                        size: 48,
                        color: viewModel.isRunning ? .red : faceColor
                    ) {
                        viewModel.toggleRunning()
                    }
                    CircleIconButton(systemImage: "forward.end.fill", size: 30, color: .gray) {
                        viewModel.skipPhase()
                    }
                }
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var faceColor: Color {
        viewModel.phase == .work ? DeckTheme.accent : .green
    }
}

// MARK: - Watchface sheet

/// Watchface in a sheet — opened by tapping the Time card (web
/// `WatchfaceModal` parity).
private struct WatchfaceSheet: View {
    private enum Face: Hashable {
        case dot
        case minimal
    }

    @State private var face: Face = .dot

    var body: some View {
        VStack(spacing: DeckTheme.Spacing.lg) {
            HStack(spacing: DeckTheme.Spacing.lg) {
                ChipButton(title: "DOT", isSelected: face == .dot) { face = .dot }
                ChipButton(title: "MINIMAL", isSelected: face == .minimal) { face = .minimal }
            }
            TimelineView(.periodic(from: .now, by: 1 / 30)) { ctx in
                faceContent(ctx.date)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .padding(DeckTheme.Spacing.xl)
        .presentationDetents([.medium, .large])
    }

    @ViewBuilder
    private func faceContent(_ now: Date) -> some View {
        switch face {
        case .dot: analogFace(now)
        case .minimal: minimalFace(now)
        }
    }

    private func analogFace(_ now: Date) -> some View {
        GeometryReader { geometry in
            let minDimension = min(geometry.size.width, geometry.size.height) * 0.7
            ZStack {
                Circle()
                    .fill(DeckTheme.surfaceRaised)
                    .overlay { Circle().stroke(DeckTheme.stroke, lineWidth: 2) }
                    .shadow(color: .black.opacity(0.4), radius: 12, y: 6)

                handDot(angle: hourAngle(now), radius: minDimension * 0.30, size: 26, color: DeckTheme.accent)
                handDot(angle: minuteAngle(now), radius: minDimension * 0.34, size: 18, color: DeckTheme.muted)
                handDot(angle: secondAngle(now), radius: minDimension * 0.38, size: 10, color: DeckTheme.faint)

                Circle().fill(.white).frame(width: 5, height: 5)
            }
            .frame(width: minDimension, height: minDimension)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(DeckTheme.Spacing.xl)
    }

    private func handDot(angle: Double, radius: CGFloat, size: CGFloat, color: Color) -> some View {
        Circle()
            .fill(color)
            .shadow(color: .black.opacity(0.4), radius: 4, y: 2)
            .frame(width: size, height: size)
            .offset(
                x: radius * sin(angle * .pi / 180),
                y: -radius * cos(angle * .pi / 180)
            )
    }

    private func minimalFace(_ now: Date) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: DeckTheme.Spacing.sm) {
                Text(hourText(now)).foregroundStyle(.primary)
                Text(":").foregroundStyle(DeckTheme.faint)
                Text(minuteText(now)).foregroundStyle(DeckTheme.accent)
                Text(":").foregroundStyle(DeckTheme.faint)
                Text(secondText(now)).foregroundStyle(.secondary)
            }
            .font(.system(size: 72, weight: .light, design: .monospaced))
            .monospacedDigit()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay {
            Circle().stroke(DeckTheme.stroke, lineWidth: 2).padding(DeckTheme.Spacing.xl)
        }
    }

    private func hourText(_ now: Date) -> String {
        ClockFormatter.two(Calendar.current.component(.hour, from: now))
    }

    private func minuteText(_ now: Date) -> String {
        ClockFormatter.two(Calendar.current.component(.minute, from: now))
    }

    private func secondText(_ now: Date) -> String {
        ClockFormatter.two(Calendar.current.component(.second, from: now))
    }

    private func hourAngle(_ now: Date) -> Double {
        let hours = Double(Calendar.current.component(.hour, from: now))
        let minutes = Double(Calendar.current.component(.minute, from: now))
        return (hours.truncatingRemainder(dividingBy: 12)) * 30 + minutes * 0.5
    }

    private func minuteAngle(_ now: Date) -> Double {
        let minutes = Double(Calendar.current.component(.minute, from: now))
        let seconds = Double(Calendar.current.component(.second, from: now))
        return minutes * 6 + seconds * 0.1
    }

    private func secondAngle(_ now: Date) -> Double {
        Double(Calendar.current.component(.second, from: now)) * 6
    }
}

// MARK: - World Clock

private struct WorldClockView: View {
    @ObservedObject var viewModel: WorldClockViewModel

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: DeckTheme.Spacing.xs) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField("Search cities…", text: $viewModel.searchQuery)
                    .textFieldStyle(.plain)
                if !viewModel.searchQuery.isEmpty {
                    Button {
                        viewModel.searchQuery = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.borderless)
                }
            }
            .padding(.vertical, DeckTheme.Spacing.sm)

            Divider()

            if rows.isEmpty {
                VStack(spacing: DeckTheme.Spacing.sm) {
                    Image(systemName: "globe")
                        .font(.largeTitle)
                        .foregroundStyle(.secondary)
                    Text("No cities match \"\(viewModel.searchQuery)\"")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, DeckTheme.Spacing.xxxl)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(rows) { row in
                            CityClockRow(
                                city: row.city,
                                time: viewModel.times[row.index],
                                weather: viewModel.weather[row.index]
                            )
                            if row.id != rows.last?.id {
                                Divider()
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }

            Divider()

            Text("Weather via Open-Meteo · 10 min")
                .font(.system(.caption2, design: .monospaced))
                .tracking(1)
                .foregroundStyle(DeckTheme.faint)
                .frame(maxWidth: .infinity)
                .padding(.vertical, DeckTheme.Spacing.xs)
        }
        .task {
            viewModel.start()
        }
        .onDisappear {
            viewModel.stop()
        }
    }

    private var rows: [CityRow] {
        viewModel.cityRows()
    }
}

private struct CityClockRow: View {
    let city: ClockCity
    let time: String
    let weather: WeatherSample?

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: DeckTheme.Spacing.xs) {
                    Text(city.label.uppercased())
                        .font(.caption2)
                        .tracking(1)
                        .foregroundStyle(DeckTheme.muted)
                    Text(city.country)
                        .font(.caption2)
                        .foregroundStyle(DeckTheme.faint)
                }
                Text(time)
                    .font(.system(.title3, design: .monospaced))
                    .monospacedDigit()
            }

            Spacer()

            if let weather {
                VStack(alignment: .trailing, spacing: 2) {
                    Text("\(Int(weather.temperatureCelsius.rounded()))°C")
                        .font(.system(.title3, design: .monospaced))
                        .monospacedDigit()
                    Text(weather.conditionText)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            } else {
                Text("…")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .frame(width: 60, alignment: .trailing)
            }
        }
        .padding(.vertical, DeckTheme.Spacing.sm)
    }
}
