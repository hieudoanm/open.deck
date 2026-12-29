import SwiftUI

/// Bookmark grid — `POST /open` launches URLs on the host desktop.
/// Web `BookmarksView` parity; the dataset is generated from
/// `packages/apps/cross/tauri/mobile/src/data/bookmarks.ts` by `scripts/gen-bookmarks.mjs`.
struct BookmarksView: View {
    @ObservedObject var model: DeckModel
    @State private var opened: String?

    private let columns = [
        GridItem(.adaptive(minimum: 150), spacing: DeckTheme.Spacing.md),
    ]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: DeckTheme.Spacing.md) {
                HStack {
                    Text("BOOKMARKS")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(DeckTheme.muted)
                        .tracking(1.5)
                    Spacer()
                    Text("\(bookmarks.count)")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(DeckTheme.faint)
                }
                LazyVGrid(columns: columns, spacing: DeckTheme.Spacing.md) {
                    ForEach(bookmarks) { bookmark in
                        BookmarkTile(bookmark: bookmark, isOpen: opened == bookmark.href) {
                            open(bookmark.href)
                        }
                    }
                }
            }
            .padding(DeckTheme.Spacing.lg)
        }
    }

    private func open(_ url: String) {
        guard let api = HostAPI(host: model.host, port: model.port, token: model.token, secure: model.secure) else { return }
        opened = url
        Task {
            try? await api.openUrl(url)
            try? await Task.sleep(for: .milliseconds(1200))
            if opened == url { opened = nil }
        }
    }
}

private struct BookmarkTile: View {
    let bookmark: Bookmark
    let isOpen: Bool
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: DeckTheme.Spacing.xs) {
                HStack(spacing: DeckTheme.Spacing.xs) {
                    Image(systemName: iconSymbol(for: bookmark.icon))
                        .font(.callout)
                        .foregroundStyle(DeckTheme.accent)
                    Text(bookmark.label)
                        .font(.callout.weight(.semibold))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                }
                Text("\(bookmark.badge.map { "\($0) · " } ?? "")\(bookmark.description)")
                    .font(.caption)
                    .foregroundStyle(DeckTheme.muted)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(DeckTheme.Spacing.md)
            .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 12))
            .overlay(
                RoundedRectangle(cornerRadius: 12)
                    .stroke(isOpen ? DeckTheme.accent : Color.clear, lineWidth: 1.5)
            )
        }
        .buttonStyle(.plain)
    }
}

/// Phosphor icon name (Pi*) → SF Symbol; falls back to `link`.
private func iconSymbol(for name: String) -> String {
    switch name {
    case "PiStarFour", "PiSparkle": return "sparkles"
    case "PiMoon": return "moon"
    case "PiMagnifyingGlass": return "magnifyingglass"
    case "PiLightning": return "bolt"
    case "PiWindowsLogo": return "macwindow"
    case "PiDrop": return "drop"
    case "PiWind": return "wind"
    case "PiInfinity": return "infinity"
    case "PiSmiley": return "face.smiling"
    case "PiChatCircle": return "bubble.left"
    case "PiWaveform": return "waveform"
    case "PiGithubLogo": return "chevron.left.forwardslash.chevron.right"
    case "PiRobot": return "cpu"
    case "PiGlobe": return "globe"
    case "PiDatabase": return "cylinder"
    case "PiCalendar": return "calendar"
    case "PiNotePencil": return "note.text"
    case "PiFolder": return "folder"
    case "PiEnvelope", "PiEnvelopeSimple": return "envelope"
    case "PiMapPin": return "mappin"
    case "PiChartBar": return "chart.bar"
    case "PiChartLine": return "chart.xyaxis.line"
    case "PiPlay": return "play"
    case "PiCheckCircle": return "checkmark.circle"
    case "PiCloudArrowUp": return "icloud.and.arrow.up"
    case "PiFileDoc": return "doc.text"
    case "PiPresentationChart": return "chart.bar.doc.horizontal"
    case "PiUsersThree": return "person.3"
    case "PiNotebook": return "notebook"
    case "PiGameController": return "gamecontroller"
    case "PiHeart": return "heart"
    case "PiCodeSimple": return "curlybraces"
    case "PiMusicNote": return "music.note"
    case "PiFacebookLogo": return "f.circle"
    case "PiCamera": return "camera"
    case "PiAlien": return "moon.stars"
    case "PiThreadsLogo": return "at"
    case "PiTwitterLogo": return "quote.bubble"
    case "PiBriefcase": return "briefcase"
    case "PiNewspaper": return "newspaper"
    case "PiPackage": return "shippingbox"
    case "PiRocket": return "paperplane"
    case "PiBookOpen": return "book"
    case "PiTrendDown": return "chart.line.downtrend.xyaxis"
    case "PiAirplane": return "airplane"
    default: return "link"
    }
}
