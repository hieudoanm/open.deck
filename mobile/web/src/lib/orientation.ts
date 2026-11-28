type OrientationLock =
  | "any"
  | "landscape"
  | "landscape-primary"
  | "landscape-secondary"
  | "natural"
  | "portrait"
  | "portrait-primary"
  | "portrait-secondary";

interface OrientationLike {
  lock?: (orientation: OrientationLock) => Promise<void>;
  addEventListener?: (type: string, listener: () => void) => void;
}

const OVERLAY_Z_INDEX = "2147483647";

let initialized = false;
let landscapeLocked = false;
let lastAttempt = 0;
let overlay: HTMLDivElement | null = null;

function orientation(): OrientationLike | undefined {
  return (screen as unknown as { orientation?: OrientationLike }).orientation;
}

function isPortrait() {
  return window.innerHeight > window.innerWidth;
}

function fullscreenElement(): Element | null {
  const doc = document as Document & {
    webkitFullscreenElement?: Element | null;
    mozFullScreenElement?: Element | null;
    msFullscreenElement?: Element | null;
  };
  return (
    document.fullscreenElement ??
    doc.webkitFullscreenElement ??
    doc.mozFullScreenElement ??
    doc.msFullscreenElement ??
    null
  );
}

async function enterFullscreen() {
  const el = document.documentElement as HTMLElement & {
    requestFullscreen?: () => Promise<void> | void;
    webkitRequestFullscreen?: () => void;
    mozRequestFullScreen?: () => void;
    msRequestFullscreen?: () => void;
  };
  const request =
    el.requestFullscreen ??
    el.webkitRequestFullscreen ??
    el.mozRequestFullScreen ??
    el.msRequestFullscreen;
  if (!request) {
    throw new Error("fullscreen unsupported");
  }
  await Promise.resolve(request.call(el));
}

async function lockLandscape(): Promise<boolean> {
  const screenOrientation = orientation();
  if (!screenOrientation?.lock) {
    return false;
  }
  try {
    await screenOrientation.lock("landscape");
    return true;
  } catch {
    // Chrome requires fullscreen before orientation.lock on Android.
  }
  if (!fullscreenElement()) {
    try {
      await enterFullscreen();
    } catch {
      return false;
    }
  }
  try {
    await screenOrientation.lock("landscape");
    return true;
  } catch {
    return false;
  }
}

function ensureOverlay() {
  if (overlay) {
    return overlay;
  }
  const el = document.createElement("div");
  el.style.cssText = [
    "position:fixed",
    "inset:0",
    `z-index:${OVERLAY_Z_INDEX}`,
    "display:none",
    "align-items:center",
    "justify-content:center",
    "background:#0b0d10",
    "color:#eef1f5",
    "font:600 18px/1.5 system-ui,-apple-system,sans-serif",
    "text-align:center",
    "padding:24px",
    "box-sizing:border-box",
  ].join(";");

  const message = document.createElement("div");
  message.textContent = "Rotate your device to landscape.";
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Try landscape lock";
  button.style.cssText = [
    "margin-top:16px",
    "padding:10px 16px",
    "border:0",
    "border-radius:10px",
    "background:#4f8cff",
    "color:#fff",
    "font:inherit",
    "cursor:pointer",
  ].join(";");
  button.addEventListener("click", () => {
    void attemptLock(true);
  });
  el.append(message, button);
  document.body.appendChild(el);
  overlay = el;
  return el;
}

function updateOverlay() {
  const el = ensureOverlay();
  el.style.display = !landscapeLocked && isPortrait() ? "flex" : "none";
}

async function attemptLock(force = false) {
  const now = Date.now();
  if (!force && now - lastAttempt < 1000) {
    updateOverlay();
    return landscapeLocked;
  }
  lastAttempt = now;
  landscapeLocked = await lockLandscape();
  updateOverlay();
  return landscapeLocked;
}

function handleViewportChange() {
  void attemptLock();
}

function handleUserGesture() {
  if (!landscapeLocked && isPortrait()) {
    void attemptLock(true);
  }
}

export function initLandscapeLock() {
  if (initialized || typeof window === "undefined") {
    return;
  }
  initialized = true;

  void attemptLock();
  window.addEventListener("orientationchange", handleViewportChange);
  window.addEventListener("resize", handleViewportChange);
  window.addEventListener("pageshow", handleViewportChange);
  window.addEventListener("pagehide", handleViewportChange);
  window.addEventListener("pointerdown", handleUserGesture, { passive: true });
  window.addEventListener("keydown", handleUserGesture);
  document.addEventListener("fullscreenchange", handleViewportChange);
  document.addEventListener("webkitfullscreenchange", handleViewportChange);
  orientation()?.addEventListener?.("change", handleViewportChange);
  updateOverlay();
}
