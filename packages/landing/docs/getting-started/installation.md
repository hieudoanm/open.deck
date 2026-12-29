# Installation

## Prerequisites

- [Rust](https://rustup.rs/) stable (server and Linux companion app)
- Android Studio or JDK 17+ (Android app)
- Xcode 16+ and [xcodegen](https://github.com/yonaskolb/XcodeGen) (iOS app)
- Swift 5.10+ (macOS companion app)

## Build the server

```sh
git clone https://github.com/hieudoanm/open.deck.git
cd open.deck/server
cargo build --release
./target/release/open-deck-server --help
```

The binary lands at `target/release/open-deck-server`.

## Build the phone app

**Android**

```sh
cd packages/apps/native/mobile/android
./gradlew installDebug
```

**iOS**

```sh
cd packages/apps/native/mobile/ios
xcodegen generate
open OpenDeck.xcodeproj
```

Then build and run the `OpenDeck` scheme on a device or simulator.

## Build the desktop companion apps

**macOS**

```sh
cd packages/apps/native/desktop/macos
swift run OpenDeckMac
```

**Linux** (GTK4 + libadwaita dev packages required)

```sh
cd packages/apps/native/desktop/linux
cargo build --release
```

**Windows**

```sh
cd packages/apps/native/desktop/windows
dotnet build OpenDeckWinUI.sln -c Release
```

## Build the web consoles

**Mobile web** (`packages/apps/cross/tauri/mobile` — the dashboard embedded in
the server binary, also wrapped for Android/iOS via Tauri)

```sh
cd packages/apps/cross/tauri/mobile
pnpm install
pnpm dev      # vite dev server
pnpm build    # tsc -b && vite build -> dist/
```

**Desktop web console** (`packages/apps/cross/tauri/desktop` — browser or Tauri
desktop app)

```sh
cd packages/apps/cross/tauri/desktop
pnpm install
pnpm dev        # vite dev server on :5174
pnpm tauri:dev  # native desktop shell
pnpm tauri:build  # release bundles (.dmg/.msi/.exe/.deb/.AppImage/.rpm)
```

## Prebuilt binaries

Binaries for released platforms are attached to the
[GitHub releases](https://github.com/hieudoanm/open.deck/releases) page — see
[Downloads](../../../downloads/) for the current matrix.
