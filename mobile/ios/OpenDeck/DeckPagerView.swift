import SwiftUI

/// Swipeable dashboard pages — the phone is meant to lie horizontally like a
/// Stream Deck, so every feature is a full-bleed page flipped with a
/// horizontal swipe (Android parity: `HorizontalPager` in `MainActivity`).
enum DeckPage: Int, Hashable, CaseIterable {
    case deck
    case control
    case clock
    case worldClock
    case system
    case ip
    case dns
    case ports
    case apps
    case workspaces
    case clipboard
    case nfc
    case bookmarks
    case calc
    case converter
    case widgets

    var title: String {
        switch self {
        case .deck: return "Deck"
        case .control: return "Control"
        case .clock: return "Clock"
        case .worldClock: return "World Clock"
        case .system: return "System"
        case .ip: return "IP"
        case .dns: return "DNS"
        case .ports: return "Ports"
        case .apps: return "Apps"
        case .workspaces: return "Workspaces"
        case .clipboard: return "Clipboard"
        case .nfc: return "NFC"
        case .bookmarks: return "Bookmarks"
        case .calc: return "Calc"
        case .converter: return "Convert"
        case .widgets: return "Info"
        }
    }

    var systemImage: String {
        switch self {
        case .deck: return "display"
        case .control: return "switch.2"
        case .clock: return "clock"
        case .worldClock: return "globe"
        case .system: return "cpu"
        case .ip: return "network"
        case .dns: return "magnifyingglass"
        case .ports: return "list.number"
        case .apps: return "square.grid.2x2"
        case .workspaces: return "rectangle.3.group"
        case .clipboard: return "doc.on.doc"
        case .nfc: return "antenna.radiowaves.left.and.right"
        case .bookmarks: return "bookmark"
        case .calc: return "plus.forwardslash.minus"
        case .converter: return "arrow.left.arrow.right"
        case .widgets: return "info.circle"
        }
    }
}

struct DeckPagerView: View {
    @ObservedObject var model: DeckModel

    var body: some View {
        TabView(selection: $model.page) {
            deckPage.tag(DeckPage.deck)
            ControlsView(model: model).tag(DeckPage.control)
            ClockView().tag(DeckPage.clock)
            WorldClockPage().tag(DeckPage.worldClock)
            SystemView(model: model).tag(DeckPage.system)
            IPView().tag(DeckPage.ip)
            DnsView().tag(DeckPage.dns)
            PortsView(model: model).tag(DeckPage.ports)
            AppsView(model: model).tag(DeckPage.apps)
            WorkspacesView(model: model).tag(DeckPage.workspaces)
            ClipboardView(model: model).tag(DeckPage.clipboard)
            NfcView(model: model).tag(DeckPage.nfc)
            BookmarksView(model: model).tag(DeckPage.bookmarks)
            CalculatorView(model: model).tag(DeckPage.calc)
            ConverterView(model: model).tag(DeckPage.converter)
            WidgetsView().tag(DeckPage.widgets)
        }
        .tabViewStyle(.page(indexDisplayMode: .never))
        // The stream page's mouse drag would fight the pager's pan gesture;
        // disable paging there — the page dots below still switch pages.
        .scrollDisabled(model.page == .deck && model.connected)
        .background(Color.black.ignoresSafeArea())
        .overlay(alignment: .bottom) {
            PageDots(current: model.page) { model.page = $0 }
                .padding(.bottom, 4)
        }
    }

    @ViewBuilder
    private var deckPage: some View {
        if model.connected {
            StreamView(model: model)
        } else {
            ConnectView(model: model)
        }
    }
}

/// Custom page indicator — tappable dots (the stock index view is not).
private struct PageDots: View {
    let current: DeckPage
    let select: (DeckPage) -> Void

    var body: some View {
        HStack(spacing: 8) {
            ForEach(DeckPage.allCases, id: \.self) { page in
                Button {
                    select(page)
                } label: {
                    Capsule()
                        .fill(page == current ? DeckTheme.accent : Color.white.opacity(0.3))
                        .frame(width: page == current ? 18 : 6, height: 6)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(page.title)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(.black.opacity(0.45), in: Capsule())
    }
}
