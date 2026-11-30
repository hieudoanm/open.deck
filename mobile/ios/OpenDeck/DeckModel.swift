import SwiftUI
import UIKit

@MainActor
final class DeckModel: ObservableObject {
    @Published var host = ""
    @Published var port = "47821"
    @Published var token = ""
    /// Secure mode: wss/https on the server's TLS port instead of ws/http.
    /// Requires the OpenDeck self-signed CA to be installed and trusted
    /// (the same profile the server's /opendeck-cert.cer provides).
    @Published var secure = false
    @Published var status = "Not connected"
    @Published var connected = false
    @Published var frame: UIImage?
    @Published var hello: HelloInfo?
    @Published var desktopStats: DesktopStats?

    // Dashboard page state — the phone lies horizontally and pages are
    // swiped left/right (parity with Android's DeckViewModel.page).
    @Published var page: DeckPage = .deck

    /// Shared calculator expression — Calculator edits, Converter reads
    /// (web `DeckPage` parity: both views share one `expression` state).
    @Published var expression = ""

    // NFC tool state (parity with Android's DeckViewModel)
    @Published var nfcInfo: TagInfo?
    @Published var nfcMessage: String?
    @Published var nfcBusy = false
    // Write composer — omni NfcHomeView parity: independent text + URI
    // fields, both optional, composed into one NDEF message.
    @Published var writeText = ""
    @Published var writeURI = ""

    let nfcService = NfcService()
    let settings = SettingsStore()
    let history = TagHistoryStore()

    private let client = DeckClient()

    init() {
        client.onFrame = { [weak self] img in
            self?.frame = img
        }
        client.onHello = { [weak self] h in
            self?.hello = h
        }
        client.onStats = { [weak self] s in
            self?.desktopStats = s
        }
        client.onState = { [weak self] ok, msg in
            guard let self else { return }
            self.status = msg
            self.connected = ok
            if !ok {
                self.frame = nil
                self.hello = nil
                self.desktopStats = nil
            }
        }
    }

    func connect() {
        let h = host.trimmingCharacters(in: .whitespaces)
        let t = token.trimmingCharacters(in: .whitespaces)
        guard !h.isEmpty, !t.isEmpty else {
            status = "Enter host and token"
            return
        }
        let scheme = secure ? "wss" : "ws"
        client.connect(urlString: "\(scheme)://\(h):\(port)/ws?token=\(t)")
    }

    /// Fill the connect form from an `opendeck://connect?host=…&port=…&token=…`
    /// deep link (the payload encoded in the desktop companions' pairing QR).
    /// Also accepts the server QR's `https://<host>:<port>/?host=…&port=…&token=…`
    /// web URL and bare `ws(s)://` socket URLs — the same links the web
    /// ConnectPage parses when pasted.
    func handleOpenURL(_ url: URL) {
        let items = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems ?? []
        func param(_ name: String) -> String? {
            items.first { $0.name == name }?.value
        }
        let scheme = url.scheme ?? ""
        let isConnectLink =
            (scheme == "opendeck" && url.host == "connect") ||
            ["http", "https", "ws", "wss"].contains(scheme)
        guard isConnectLink else { return }

        // opendeck/http(s) links carry everything in query params; ws(s)
        // socket URLs take host/port from the authority instead.
        let linkHost = param("host") ?? (["ws", "wss"].contains(scheme) ? url.host : nil)
        let linkPort = param("port") ?? (["ws", "wss"].contains(scheme) ? url.port.map(String.init) : nil)
        let linkToken = param("token")
        let linkTlsPort = param("tls_port")

        // Secure mode: explicit wss/https links and opendeck links carrying
        // `tls_port` (emitted by current desktop companions) mean wss/https.
        switch scheme {
        case "wss", "https": secure = true
        case "ws": secure = false
        default: if linkTlsPort != nil { secure = true }
        }
        if let h = linkHost, !h.isEmpty { host = h }
        // In secure mode the TLS port wins when the link provides it; for
        // https links `port` already IS the TLS port.
        let effectivePort = secure ? (linkTlsPort ?? linkPort) : linkPort
        if let p = effectivePort, !p.isEmpty { port = p }
        if let t = linkToken, !t.isEmpty { token = t }
        status = "Pairing details filled — tap Connect"
    }

    /// Paste a pairing link from the clipboard into the connect form —
    /// parity with the web ConnectPage's "paste a pairing link" field.
    func pastePairingLink() {
        guard let text = UIPasteboard.general.string,
              let url = URL(string: text.trimmingCharacters(in: .whitespacesAndNewlines))
        else {
            status = "Clipboard has no pairing link"
            return
        }
        let before = (host, port, token)
        handleOpenURL(url)
        if (host, port, token) == before {
            status = "Not a pairing link"
        }
    }

    // MARK: - NFC tools

    /// First `opendeck://connect` URI record on the tag, if any — the same
    /// payload the desktop QR encodes (parity with Android's connectUri).
    private static func connectURI(in info: TagInfo) -> String? {
        for record in info.ndefRecords {
            if case let .uri(uri) = record, uri.hasPrefix("opendeck://connect") {
                return uri
            }
        }
        return nil
    }

    /// First web URL on the tag — used by the "auto-open URLs" setting
    /// (omni/Android `auto_open_url` parity).
    private static func firstOpenableURL(in info: TagInfo) -> URL? {
        for record in info.ndefRecords {
            if case let .uri(uri) = record,
               uri.hasPrefix("http://") || uri.hasPrefix("https://"),
               let url = URL(string: uri)
            {
                return url
            }
        }
        return nil
    }

    func openNfc() {
        if nfcMessage == nil {
            nfcMessage = "Tap Scan, then hold your iPhone near a tag"
        }
        page = .nfc
    }

    func closeNfc() {
        page = .deck
        nfcInfo = nil
        nfcMessage = nil
    }

    /// User-initiated read scan (iOS has no ambient tag dispatch).
    func scanNfc() async {
        guard !nfcBusy else { return }
        nfcBusy = true
        nfcMessage = "Scanning…"
        do {
            let info = try await nfcService.readTag()
            nfcBusy = false
            history.record(info)
            if let uri = Self.connectURI(in: info), let url = URL(string: uri) {
                handleOpenURL(url)
                page = .deck
                nfcMessage = "Pairing details filled — tap Connect"
            } else {
                nfcInfo = info
                nfcMessage = nil
                if settings.autoOpenUrl, let url = Self.firstOpenableURL(in: info) {
                    UIApplication.shared.open(url, options: [:], completionHandler: nil)
                }
            }
        } catch {
            nfcBusy = false
            nfcMessage = (error as? NfcError) == .cancelled ? nil : error.localizedDescription
        }
    }

    /// Compose text/URI records and write them, then present the write
    /// session (omni `composerRecords`/`writeToTag` parity).
    func writeNfc() async {
        var records: [NdefRecord] = []
        let text = writeText.trimmingCharacters(in: .whitespacesAndNewlines)
        if !text.isEmpty { records.append(.text(text, languageCode: "en")) }
        let uri = writeURI.trimmingCharacters(in: .whitespacesAndNewlines)
        if !uri.isEmpty { records.append(.uri(uri)) }
        guard !records.isEmpty else {
            nfcMessage = "Enter a text or URI value first"
            return
        }
        nfcBusy = true
        nfcMessage = "Writing…"
        do {
            try await nfcService.writeTag(records)
            nfcBusy = false
            nfcMessage = "Wrote \(records.count) record(s) to tag"
            writeText = ""
            writeURI = ""
        } catch {
            nfcBusy = false
            nfcMessage = (error as? NfcError) == .cancelled ? nil : error.localizedDescription
        }
    }

    func disconnect() {
        client.disconnect()
        connected = false
        frame = nil
        hello = nil
    }

    func mouseMove(x: Int, y: Int) { client.sendMouseMove(x: x, y: y) }
    func mouseButton(_ button: String, state: String) {
        client.sendMouseButton(button, state: state)
    }
    func key(_ key: String) { client.sendKey(key) }
}
