import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const manifestPath = resolve(
  "src-tauri/gen/android/app/src/main/AndroidManifest.xml",
);

if (!existsSync(manifestPath)) {
  console.log(
    "Android project not initialized yet; run `pnpm tauri:android:init` after installing the Android SDK/NDK.",
  );
  process.exit(0);
}

const xml = readFileSync(manifestPath, "utf8");
if (xml.includes("android:screenOrientation")) {
  console.log("AndroidManifest.xml already sets android:screenOrientation.");
  process.exit(0);
}

const updated = xml.replace(/<activity\b[^>]*>/g, (tag) =>
  tag.includes("android:screenOrientation")
    ? tag
    : tag.replace(
        "<activity",
        '<activity android:screenOrientation="landscape"',
      ),
);

if (updated === xml) {
  console.error("No <activity> tag found in AndroidManifest.xml.");
  process.exit(1);
}

writeFileSync(manifestPath, updated);
console.log(
  'Set android:screenOrientation="landscape" in AndroidManifest.xml.',
);
