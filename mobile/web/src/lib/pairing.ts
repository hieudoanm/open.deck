import type { Creds } from "../pages/ConnectPage";

// Parse a pairing link into connect-form creds. Accepts the payloads a user
// is likely to paste: the desktop companions' `opendeck://connect` deep link,
// the server QR's `https://<host>:<port>/?host=…&port=…&token=…` web URL, and
// bare `ws(s)://<host>:<port>/ws?token=…` socket URLs.
export const parsePairingLink = (text: string): Partial<Creds> | null => {
  const trimmed = text.trim();
  if (!trimmed) return null;

  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return null;
  }

  const params = url.searchParams;
  const out: Partial<Creds> = {};

  if (url.protocol === "opendeck:" && url.hostname === "connect") {
    const host = params.get("host");
    const port = params.get("port");
    const token = params.get("token");
    if (host) out.host = host;
    if (port) out.port = port;
    if (token) out.token = token;
    return Object.keys(out).length ? out : null;
  }

  if (url.protocol === "http:" || url.protocol === "https:") {
    const host = params.get("host") ?? url.hostname;
    const port = params.get("port") ?? (url.port || undefined);
    const token = params.get("token");
    if (host) out.host = host;
    if (port) out.port = port;
    if (token) out.token = token;
    return token || params.get("host") ? out : null;
  }

  if (url.protocol === "ws:" || url.protocol === "wss:") {
    if (url.hostname) out.host = url.hostname;
    if (url.port) out.port = url.port;
    const token = params.get("token");
    if (token) out.token = token;
    return Object.keys(out).length ? out : null;
  }

  return null;
};
