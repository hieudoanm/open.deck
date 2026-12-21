import { PiAndroidLogo, PiAppleLogo } from "react-icons/pi";
import { pageCls, pageTitleCls } from "../lib/ui";

const GITHUB = "https://github.com/hieudoanm/open.deck";
const RELEASES = `${GITHUB}/releases`;
const APK = `${RELEASES}/latest/download/mobile-android-open-deck.apk`;

// NFC tag read/write + pairing tags need native APIs — browsers can't do it.
// This page explains the gap and points at the native clients.
export const NfcView = () => {
  return (
    <section className={pageCls}>
      <div className={pageTitleCls}>NFC</div>
      <div className="bg-base-200 border-neutral flex min-h-0 flex-1 flex-col items-center justify-center gap-3 rounded-2xl border p-6 text-center">
        <div className="text-lg font-bold">Not available on web</div>
        <p className="text-muted max-w-sm text-sm">
          NFC tag reading, writing, and pairing tags require native hardware
          access. Install the OpenDeck app on Android or iPhone to use them.
        </p>
        <div className="mt-2 flex flex-wrap items-center justify-center gap-2">
          <a className="btn btn-primary btn-sm gap-1.5" href={APK} download>
            <PiAndroidLogo /> Android APK
          </a>
          <a
            className="btn btn-outline btn-sm gap-1.5"
            href={RELEASES}
            target="_blank"
            rel="noreferrer"
          >
            <PiAppleLogo /> iOS &amp; releases
          </a>
        </div>
        <p className="text-muted text-xs">
          Or build from source — see{" "}
          <a
            className="link link-primary"
            href={`${GITHUB}/blob/main/packages/apps/mobile/native/ios/README.md`}
            target="_blank"
            rel="noreferrer"
          >
            packages/apps/mobile/native/ios
          </a>{" "}
          and{" "}
          <a
            className="link link-primary"
            href={`${GITHUB}/blob/main/packages/apps/mobile/native/android/README.md`}
            target="_blank"
            rel="noreferrer"
          >
            packages/apps/mobile/native/android
          </a>
          .
        </p>
      </div>
    </section>
  );
};
