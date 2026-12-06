import SwiftUI

/// DNS lookup — split out of `IPView` into its own pager page (web
/// `DnsView` parity).
struct DnsView: View {
    @StateObject private var vm = IPViewModel()

    var body: some View {
        ScrollView {
            DeckCard(title: "DNS Lookup") {
                HStack(spacing: DeckTheme.Spacing.sm) {
                    TextField("domain.com", text: $vm.domain)
                        .textFieldStyle(.roundedBorder)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .onSubmit { Task { await vm.lookupDNS() } }
                    Button("Look up") { Task { await vm.lookupDNS() } }
                        .buttonStyle(.bordered)
                        .disabled(vm.domain.trimmingCharacters(in: .whitespaces).isEmpty)
                }

                switch vm.dnsState {
                case .idle:
                    EmptyView()
                case .loading:
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, DeckTheme.Spacing.md)
                case let .loaded(response):
                    Text(response.answersText)
                        .font(.caption.monospaced())
                        .foregroundStyle(.primary)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                case let .failed(message):
                    Text(message)
                        .font(.caption)
                        .foregroundStyle(.red)
                }
            }
            .padding(DeckTheme.Spacing.xl)
        }
    }
}
