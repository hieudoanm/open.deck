import { useCallback, useEffect, useRef, useState } from "react";

export type WakeState = "on" | "off" | "unsupported" | null;

const IS_IOS =
  /iP(hone|ad|od)/.test(navigator.userAgent) ||
  (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);

// Keeps the screen awake while mounted: native Screen Wake Lock where
// available (secure contexts), plus a hidden muted looping video — iOS
// keeps the display on during video playback. iOS always runs the video
// fallback too: Wake Lock is HTTPS-only and silently ineffective in Home
// Screen web apps before iOS 18.4 (WebKit bug 254545).
export const useWakeLock = (): WakeState => {
  const [state, setState] = useState<WakeState>(null);
  const sentinelRef = useRef<WakeLockSentinel | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const wakeHeldRef = useRef(false);
  const videoPlayingRef = useRef(false);

  const syncState = useCallback(() => {
    setState(wakeHeldRef.current || videoPlayingRef.current ? "on" : "off");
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
      v.style.cssText =
        "position:fixed;width:1px;height:1px;opacity:0;pointer-events:none;";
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
        /* fall through to the video fallback */
      }
    }
    if (IS_IOS || !locked) playVideo();
    syncState();
  }, [playVideo, syncState]);

  useEffect(() => {
    // iOS requires a user gesture before media can play — keep retrying on
    // any interaction until the video is actually playing.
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
    };
    document.addEventListener("pointerdown", kick);
    document.addEventListener("keydown", kick);
    document.addEventListener("touchend", kick);
    return () => {
      document.removeEventListener("pointerdown", kick);
      document.removeEventListener("keydown", kick);
      document.removeEventListener("touchend", kick);
    };
  }, [syncState]);

  useEffect(() => {
    // Deferred so state updates land outside the synchronous effect pass.
    const t = setTimeout(() => void acquire(), 0);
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
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("pageshow", onPageShow);
      sentinelRef.current?.release().catch(() => {});
      sentinelRef.current = null;
      wakeHeldRef.current = false;
      videoRef.current?.pause();
      videoPlayingRef.current = false;
    };
  }, [acquire]);

  return state;
};
