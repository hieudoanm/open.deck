import { useEffect, useState } from "react";
import QRCode from "qrcode";

/** Render a QR code payload to a PNG data URL (the `qrcode` browser build). */
export const useQrDataUrl = (text: string): string | null => {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    if (!text) {
      const t = setTimeout(() => {
        if (!cancelled) setUrl(null);
      }, 0);
      return () => {
        cancelled = true;
        clearTimeout(t);
      };
    }
    QRCode.toDataURL(text, {
      errorCorrectionLevel: "M",
      margin: 1,
      width: 320,
      color: { dark: "#0b0d10", light: "#ffffff" },
    })
      .then((dataUrl) => {
        if (!cancelled) setUrl(dataUrl);
      })
      .catch(() => {
        if (!cancelled) setUrl(null);
      });
    return () => {
      cancelled = true;
    };
  }, [text]);

  return url;
};
