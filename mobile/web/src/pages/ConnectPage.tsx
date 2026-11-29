import { useState } from "react";
import { parsePairingLink } from "../lib/pairing";

export interface Creds {
  host: string;
  port: string;
  token: string;
}

export const ConnectPage = ({
  creds,
  onChange,
  onConnect,
  status,
  statusCls,
}: {
  creds: Creds;
  onChange: (c: Creds) => void;
  onConnect: () => void;
  status: string;
  statusCls: string;
}) => {
  const [connecting, setConnecting] = useState(false);
  const [link, setLink] = useState("");
  const [linkMsg, setLinkMsg] = useState("");

  // Accept a pasted pairing link (opendeck://connect?…, the server QR's
  // https URL, or a ws(s):// socket URL) — same payload the native apps get
  // from deep links and NFC pairing tags.
  const applyLink = (value: string) => {
    setLink(value);
    const parsed = parsePairingLink(value);
    if (!parsed) {
      setLinkMsg("");
      return;
    }
    onChange({ ...creds, ...parsed });
    setLinkMsg("Pairing details filled — tap Connect");
  };
  return (
    <div className="flex h-full items-center justify-center p-6">
      <div className="card bg-base-200 border-neutral w-full max-w-sm border p-7">
        <h1 className="m-0 mb-1 text-2xl font-bold tracking-tight">OpenDeck</h1>
        <div className="text-muted mb-5 text-sm">
          Your desktop, at a glance.
        </div>
        <div className="flex gap-2.5">
          <label className="fieldset flex-1">
            <span className="text-muted mb-1 block text-xs tracking-wider uppercase">
              Host
            </span>
            <input
              className="input input-bordered w-full"
              value={creds.host}
              placeholder="192.168.1.10"
              spellCheck={false}
              onChange={(e) => onChange({ ...creds, host: e.target.value })}
            />
          </label>
          <label className="fieldset w-24">
            <span className="text-muted mb-1 block text-xs tracking-wider uppercase">
              Port
            </span>
            <input
              className="input input-bordered w-full"
              value={creds.port}
              inputMode="numeric"
              spellCheck={false}
              onChange={(e) => onChange({ ...creds, port: e.target.value })}
            />
          </label>
        </div>
        <label className="fieldset mt-3">
          <span className="text-muted mb-1 block text-xs tracking-wider uppercase">
            Pairing token
          </span>
          <input
            className="input input-bordered w-full"
            value={creds.token}
            placeholder="printed by open-deck-server"
            spellCheck={false}
            onChange={(e) => onChange({ ...creds, token: e.target.value })}
          />
        </label>
        <label className="fieldset mt-3">
          <span className="text-muted mb-1 block text-xs tracking-wider uppercase">
            Or paste a pairing link
          </span>
          <input
            className="input input-bordered w-full"
            value={link}
            placeholder="opendeck://connect?host=…&port=…&token=…"
            spellCheck={false}
            onChange={(e) => applyLink(e.target.value)}
          />
          {linkMsg && (
            <span className="text-success mt-1 block text-xs">{linkMsg}</span>
          )}
        </label>
        <button
          className="btn btn-primary mt-1.5 w-full"
          disabled={connecting}
          onClick={() => {
            setConnecting(true);
            onConnect();
          }}
        >
          {connecting ? "Connecting…" : "Connect"}
        </button>
        <div className={`mt-3 min-h-5 text-center text-xs ${statusCls}`}>
          {status}
        </div>
        <div className="text-muted mt-4 text-center text-xs">
          Same Wi-Fi as your computer · free &amp; local
        </div>
      </div>
    </div>
  );
};
