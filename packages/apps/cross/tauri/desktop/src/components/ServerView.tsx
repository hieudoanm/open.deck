import { useMemo, useState } from "react";
import { PiCheck, PiCopy, PiTerminal } from "react-icons/pi";
import type { HelloMsg, StatusMsg } from "../types";
import { pageTitleCls, rowCls } from "../lib/ui";

const Field = ({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}) => (
  <label className="fieldset">
    <span className="text-muted mb-1 block text-xs tracking-wider uppercase">
      {label}
    </span>
    {children}
  </label>
);

const inputCls =
  "input input-bordered w-full bg-base-300 text-sm focus:outline-primary";

/** Server — ports the native companions' settings panel. Browsers can't
 *  spawn `open-deck-server`, so this builds the launch command for the
 *  flags the natives expose (port/fps/quality/max-width/token) and shows
 *  the live server's actual configuration read back from `/status` + the
 *  WebSocket `hello` frame. */
export const ServerView = ({
  host,
  port,
  token,
  hello,
  server,
}: {
  host: string;
  port: string;
  token: string;
  hello: HelloMsg | null;
  server: StatusMsg | null;
}) => {
  const [p, setP] = useState(port || "47821");
  const [fps, setFps] = useState("15");
  const [quality, setQuality] = useState("70");
  const [maxWidth, setMaxWidth] = useState("1280");
  const [customToken, setCustomToken] = useState("");
  const [copied, setCopied] = useState(false);

  const command = useMemo(() => {
    const parts = ["open-deck-server"];
    if (p && p !== "47821") parts.push(`--port ${p}`);
    else parts.push(`--port ${p || "47821"}`);
    if (fps && fps !== "15") parts.push(`--fps ${fps}`);
    if (quality && quality !== "70") parts.push(`--quality ${quality}`);
    if (maxWidth && maxWidth !== "1280") parts.push(`--max-width ${maxWidth}`);
    if (customToken.trim()) parts.push(`--token ${customToken.trim()}`);
    return parts.join(" \\\n  ");
  }, [p, fps, quality, maxWidth, customToken]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard unavailable */
    }
  };

  const embedded =
    window.location.hostname === host &&
    window.location.port === (port || "47821");

  return (
    <div className="grid h-full min-h-0 grid-cols-2 gap-4 overflow-y-auto p-1">
      <section className="bg-base-200 border-neutral flex flex-col rounded-2xl border p-5">
        <div className={pageTitleCls}>Running server</div>
        <div className="flex flex-col gap-1 text-sm">
          <div className={rowCls}>
            <span className="text-muted">Endpoint</span>
            <span className="font-mono">
              {host}:{port}
            </span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">Mode</span>
            <span>
              {embedded ? "served by open-deck-server" : "remote client"}
            </span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">Clients</span>
            <span>{server?.clients ?? "—"}</span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">Monitor</span>
            <span>
              {server
                ? `${server.desktop_width}×${server.desktop_height}`
                : "—"}
            </span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">FPS</span>
            <span>{server?.fps ?? hello?.fps ?? "—"}</span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">Stream</span>
            <span>
              {hello ? `${hello.stream_width}×${hello.stream_height}` : "—"}
            </span>
          </div>
          <div className={rowCls}>
            <span className="text-muted">Token</span>
            <span className="truncate font-mono">{token || "—"}</span>
          </div>
        </div>
        <div className="text-muted mt-4 text-xs leading-relaxed">
          The native companions (GTK/SwiftUI/WinUI) locate and spawn the server
          binary themselves. A browser page can&apos;t launch processes — this
          panel mirrors their settings as a ready-to-run command instead. When
          this UI is served by the server itself (
          <code>crates/open-deck-server/web</code>), the server is already
          running.
        </div>
      </section>

      <section className="bg-base-200 border-neutral flex flex-col rounded-2xl border p-5">
        <div className={pageTitleCls}>Launch command</div>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Port">
            <input
              className={inputCls}
              value={p}
              inputMode="numeric"
              onChange={(e) => setP(e.target.value)}
            />
          </Field>
          <Field label="FPS">
            <input
              className={inputCls}
              value={fps}
              inputMode="numeric"
              onChange={(e) => setFps(e.target.value)}
            />
          </Field>
          <Field label="JPEG quality">
            <input
              className={inputCls}
              value={quality}
              inputMode="numeric"
              onChange={(e) => setQuality(e.target.value)}
            />
          </Field>
          <Field label="Max width">
            <input
              className={inputCls}
              value={maxWidth}
              inputMode="numeric"
              onChange={(e) => setMaxWidth(e.target.value)}
            />
          </Field>
          <div className="col-span-2">
            <Field label="Token (optional — random when empty)">
              <input
                className={inputCls}
                value={customToken}
                placeholder="OPENSDECK_TOKEN also works"
                spellCheck={false}
                onChange={(e) => setCustomToken(e.target.value)}
              />
            </Field>
          </div>
        </div>
        <div className="bg-base-300 mt-3 rounded-xl p-3">
          <div className="mb-1 flex items-center justify-between">
            <span className="text-muted flex items-center gap-1 text-xs">
              <PiTerminal /> open-deck-server
            </span>
            <button className="btn btn-ghost btn-xs" onClick={copy}>
              {copied ? <PiCheck className="text-success" /> : <PiCopy />}
              {copied ? "Copied" : "Copy"}
            </button>
          </div>
          <pre className="overflow-x-auto font-mono text-xs whitespace-pre-wrap">
            {command}
          </pre>
        </div>
        <div className="text-muted mt-3 text-xs leading-relaxed">
          Defaults match the server CLI: port 47821, 15 fps, quality 70, 1280 px
          max width. TLS is always on — the HTTPS port is port + 1 (needed for
          iOS Screen Wake Lock).
        </div>
      </section>
    </div>
  );
};
