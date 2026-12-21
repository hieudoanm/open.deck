import { useCallback, useEffect, useRef, useState } from "react";

// "awake" = native Screen Wake Lock held; "playing" = hidden-video fallback
// is keeping the display on (no usable wake lock).
export type WakeState = "awake" | "playing" | "off" | null;

export interface WakeStatus {
  state: WakeState;
  /** Human-readable reason the current state was reached (badge tooltip). */
  detail: string;
}

const IS_IOS =
  /iP(hone|ad|od)/.test(navigator.userAgent) ||
  (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);

// Keeps the screen awake while mounted: native Screen Wake Lock where
// available (secure contexts), plus a nearly invisible muted looping video —
// iOS keeps the display on during video playback. iOS always runs the video
// fallback too: Wake Lock is HTTPS-only and silently ineffective in Home
// Screen web apps before iOS 18.4 (WebKit bug 254545).
export const useWakeLock = (): WakeStatus => {
  const [state, setState] = useState<WakeState>(null);
  const [detail, setDetail] = useState("");
  const sentinelRef = useRef<WakeLockSentinel | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const wakeHeldRef = useRef(false);
  const videoPlayingRef = useRef(false);
  const fallbackReasonRef = useRef("wake lock unavailable");

  const syncState = useCallback(() => {
    if (wakeHeldRef.current) {
      setState("awake");
      setDetail("screen wake lock API");
    } else if (videoPlayingRef.current) {
      setState("playing");
      setDetail(`video fallback — ${fallbackReasonRef.current}`);
    } else {
      setState("off");
      setDetail("no wake lock");
    }
  }, []);

  const ensureVideo = useCallback(() => {
    if (!videoRef.current) {
      const v = document.createElement("video");
      v.src = "wake.mp4";
      v.loop = true;
      v.muted = true;
      v.autoplay = true;
      v.playsInline = true;
      v.setAttribute("playsinline", "");
      v.setAttribute("webkit-playsinline", "");
      v.setAttribute("muted", "");
      v.preload = "auto";
      v.disablePictureInPicture = true;
      // iOS only counts a video as playing — and keeps the screen awake —
      // while it is visible in the viewport. opacity:0 counts as hidden and
      // gets suspended; 0.01 is the lowest value iOS still treats as visible.
      v.style.cssText =
        "position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:0.01;pointer-events:none;";
      // Like NoSleep.js: keep currentTime moving with random seeks so WebKit
      // treats playback as continuously active instead of a short loop.
      v.addEventListener("loadedmetadata", () => {
        if (v.duration > 1) {
          v.addEventListener("timeupdate", () => {
            if (v.currentTime > 0.5) v.currentTime = Math.random();
          });
        }
      });
      document.body.appendChild(v);
      videoRef.current = v;
    }
    return videoRef.current;
  }, []);

  const playVideo = useCallback(() => {
    ensureVideo()
      .play()
      .then(() => {
        videoPlayingRef.current = true;
        syncState();
      })
      .catch(() => {
        videoPlayingRef.current = false;
        syncState();
      });
  }, [ensureVideo, syncState]);

  const acquire = useCallback(async () => {
    let locked = false;
    if ("wakeLock" in navigator && !sentinelRef.current) {
      try {
        const s = await navigator.wakeLock.request("screen");
        sentinelRef.current = s;
        wakeHeldRef.current = true;
        locked = true;
        s.addEventListener("release", () => {
          sentinelRef.current = null;
          wakeHeldRef.current = false;
          syncState();
        });
      } catch {
        fallbackReasonRef.current =
          "wake lock request rejected (needs HTTPS + user gesture?)";
      }
    } else if (!("wakeLock" in navigator)) {
      fallbackReasonRef.current =
        window.isSecureContext === false
          ? "not a secure context (open the https:// URL)"
          : "wake lock API unavailable (iOS < 16.4 or restricted)";
    }
    if (IS_IOS || !locked) playVideo();
    syncState();
  }, [playVideo, syncState]);

  useEffect(() => {
    // iOS requires a user gesture before media can play — and Safari may
    // also require activation before granting a wake lock. Keep retrying on
    // any interaction until whichever mechanism engages.
    const kick = () => {
      const v = videoRef.current;
      if (v?.paused) {
        v.play()
          .then(() => {
            videoPlayingRef.current = true;
            syncState();
          })
          .catch(() => {});
      }
      if (!wakeHeldRef.current && !sentinelRef.current) void acquire();
    };
    document.addEventListener("pointerdown", kick);
    document.addEventListener("keydown", kick);
    document.addEventListener("touchend", kick);
    return () => {
      document.removeEventListener("pointerdown", kick);
      document.removeEventListener("keydown", kick);
      document.removeEventListener("touchend", kick);
    };
  }, [acquire, syncState]);

  useEffect(() => {
    // Deferred so state updates land outside the synchronous effect pass.
    const t = setTimeout(() => void acquire(), 0);
    // WebKit can suspend the video when it decides the page is idle — nudge
    // it back every few seconds while a fallback is supposed to be active.
    const watchdog = window.setInterval(() => {
      if ((IS_IOS || !sentinelRef.current) && videoRef.current?.paused) {
        playVideo();
      }
    }, 5000);
    const onVis = () => {
      if (document.visibilityState === "visible") void acquire();
    };
    const onPageShow = (e: PageTransitionEvent) => {
      if (e.persisted) void acquire();
    };
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("pageshow", onPageShow);
    return () => {
      clearTimeout(t);
      window.clearInterval(watchdog);
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("pageshow", onPageShow);
      sentinelRef.current?.release().catch(() => {});
      sentinelRef.current = null;
      wakeHeldRef.current = false;
      videoRef.current?.pause();
      videoPlayingRef.current = false;
    };
  }, [acquire, playVideo]);

  return { state, detail };
};
