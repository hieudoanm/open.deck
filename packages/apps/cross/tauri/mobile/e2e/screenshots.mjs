/**
 * E2E screenshot capture — renders the production Vite bundle (dist/) in
 * headless Chromium and saves mobile PNGs of the serverless states (the
 * connect flow) into ../screenshots/. Deck pages require a live
 * open-deck-server and are intentionally out of scope here.
 *
 * Usage: pnpm e2e:screenshots   (run `pnpm build` first if dist/ is stale)
 */

import { createServer } from "node:http";
import { mkdir, readFile, stat } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const DIST_DIR = join(ROOT, "dist");
const SHOTS_DIR = join(ROOT, "screenshots");

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
  ".webmanifest": "application/manifest+json",
  ".mp4": "video/mp4",
};

async function resolveFile(urlPath) {
  let file = normalize(join(DIST_DIR, decodeURIComponent(urlPath)));
  if (file !== DIST_DIR && !file.startsWith(`${DIST_DIR}${sep}`)) return null;
  const fileStat = await stat(file).catch(() => null);
  if (fileStat?.isDirectory()) file = join(file, "index.html");
  return (await stat(file).catch(() => null))?.isFile() ? file : null;
}

function serve() {
  return new Promise((resolve) => {
    const server = createServer(async (req, res) => {
      const file = await resolveFile(
        new URL(req.url ?? "/", "http://localhost").pathname,
      );
      if (!file) {
        res.writeHead(404).end("not found");
        return;
      }
      res.writeHead(200, {
        "content-type": MIME[extname(file)] ?? "application/octet-stream",
        "cache-control": "no-store",
      });
      res.end(await readFile(file));
    });
    server.listen(0, "127.0.0.1", () => resolve(server));
  });
}

if (!(await stat(DIST_DIR).catch(() => null))?.isDirectory()) {
  throw new Error(
    `production bundle not found at ${DIST_DIR}; run pnpm build first`,
  );
}

await mkdir(SHOTS_DIR, { recursive: true });
const server = await serve();
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();

try {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
  });
  const page = await context.newPage();

  await page.goto(base, { waitUntil: "networkidle" });
  await page.waitForTimeout(1000);
  await page.screenshot({ path: join(SHOTS_DIR, "00-connect.png") });
  console.log("saved screenshots/00-connect.png");

  // Pairing-link paste path: the field parses opendeck:// links inline.
  const paste = page
    .getByPlaceholder(/pairing|opendeck|link/i)
    .or(page.locator('input[type="text"]').last());
  if (await paste.count()) {
    await paste
      .first()
      .fill("opendeck://connect?host=192.168.1.10&port=47821&token=demo");
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(SHOTS_DIR, "01-connect-pairing.png") });
    console.log("saved screenshots/01-connect-pairing.png");
  }
  await context.close();
} finally {
  await browser.close();
  server.close();
}
