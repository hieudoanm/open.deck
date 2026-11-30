import { useEffect, useMemo, useState } from "react";
import { PiCheck, PiCopy, PiDesktop, PiWifiHigh } from "react-icons/pi";
import { useQrDataUrl } from "../lib/qr";
import { pageTitleCls } from "../lib/ui";

interface IpInterface {
  name: string;
  addresses: string[];
}

const isPrivateV4 = (ip: string) =>
  /^10\./.test(ip) ||
  /^192\.168\./.test(ip) ||
  /^172\.(1[6-9]|2\d|3[01])\./.test(ip);

/** Best-effort LAN IPv4 for the QR payload — prefers en* interfaces, then
 *  any private IPv4 reported by `GET /net/ip`. */
const pickLanHost = async (
  base: string,
  token: string,
): Promise<string | null> => {
  try {
    const r = await fetch(`${base}/net/ip?token=${encodeURIComponent(token)}`);
    const data = (await r.json()) as { interfaces?: IpInterface[] };
    const ifaces = data.interfaces ?? [];
    const en = ifaces.filter((i) => /^en|^eth|^wlan|^wl/i.test(i.name));
    for (const group of [en, ifaces]) {
      for (const iface of group) {
        for (const addr of iface.addresses) {
          const ip = addr.split("/")[0];
          if (isPrivateV4(ip)) return ip;
        }
      }
    }
  } catch {
    /* fall through */
  }
  return null;
};

const CopyButton = ({ text, label }: { text: string; label: string }) => {
  const [copied, setCopied] = useState(false);
  return (
    <button
      className="btn btn-ghost btn-xs"
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(text);
          setCopied(true);
          setTimeout(() => setCopied(false), 1500);
        } catch {
          /* clipboard unavailable */
        }
      }}
    >
      {copied ? <PiCheck className="text-success" /> : <PiCopy />}
      {label}
    </button>
  );
};

/** Pairing — the desktop companions' QR panel: renders the same
 *  `opendeck://connect?host=…&port=…&token=…` payload the native apps show,
 *  plus the server's https web URL and a link into this console. */
export const PairingView = ({
  host,
  port,
  token,
  base,
  secure,
}: {
  host: string;
  port: string;
  token: string;
  base: string;
  secure: boolean;
}) => {
  const [lanHost, setLanHost] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    pickLanHost(base, token).then((h) => live && setLanHost(h));
    return () => {
      live = false;
    };
  }, [base, token]);

  const qrHost = lanHost ?? host;
  const deepLink = `opendeck://connect?host=${encodeURIComponent(qrHost)}&port=${encodeURIComponent(port)}&token=${encodeURIComponent(token)}`;
  const webUrl = `${base}/?host=${encodeURIComponent(qrHost)}&port=${encodeURIComponent(port)}&token=${encodeURIComponent(token)}`;
  const qr = useQrDataUrl(deepLink);
  const wsUrl = `${secure ? "wss" : "ws"}://${qrHost}:${port}/ws?token=${encodeURIComponent(token)}`;

  const localhost = /^(localhost|127\.|0\.0\.0\.0|\[::1\])/.test(host);

  const rows = useMemo(
    () => [
      ["Deep link", deepLink],
      ["Web console", webUrl],
      ["WebSocket", wsUrl],
      ["Pairing token", token],
    ],
    [deepLink, webUrl, wsUrl, token],
  );

  return (
    <div className="grid h-full min-h-0 grid-cols-2 gap-4 overflow-y-auto p-1">
      <section className="bg-base-200 border-neutral flex flex-col items-center rounded-2xl border p-6">
        <div className={pageTitleCls}>Pair with the phone app</div>
        <div className="rounded-2xl bg-white p-4">
          {qr ? (
            <img src={qr} alt="pairing QR code" className="block size-64" />
          ) : (
            <div className="flex size-64 items-center justify-center text-sm text-black/50">
              Generating…
            </div>
          )}
        </div>
        <div className="text-muted mt-3 flex items-center gap-1.5 text-xs">
          <PiWifiHigh />
          {lanHost
            ? `LAN address ${lanHost}`
            : localhost
              ? "connected via localhost — QR uses this host"
              : `QR uses ${qrHost}`}
        </div>
        {localhost && !lanHost && (
          <div className="text-warning mt-1 text-center text-xs">
            localhost isn&apos;t reachable from a phone — connect using the
            machine&apos;s LAN IP.
          </div>
        )}
      </section>

      <section className="bg-base-200 border-neutral flex flex-col rounded-2xl border p-6">
        <div className={pageTitleCls}>Connection details</div>
        <ul className="flex flex-col gap-2">
          {rows.map(([label, value]) => (
            <li key={label} className="bg-base-300 rounded-xl px-3 py-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted text-xs">{label}</span>
                <CopyButton text={value} label="Copy" />
              </div>
              <div className="mt-0.5 truncate font-mono text-xs">{value}</div>
            </li>
          ))}
        </ul>
        <div className="text-muted mt-4 text-xs leading-relaxed">
          The QR encodes the same <code>opendeck://connect</code> payload the
          native companions render — scan it with the phone app to pair. The web
          console URL above opens this UI pre-connected.
        </div>
        <a
          className="btn btn-primary mt-auto w-full"
          href={webUrl}
          target="_blank"
          rel="noreferrer"
        >
          <PiDesktop /> Open web console
        </a>
      </section>
    </div>
  );
};
