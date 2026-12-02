// open-deck-ctl — macOS host-control helper invoked by open-deck-server.
// Subcommands: bt-get|bt-set <0|1>, kbd-list, kbd-next,
//              bri-get, bri-set <0-100>, disk,
//              ws-perm, ws-list, ws-restore <plan.json>
import Foundation
import CoreGraphics
import Carbon
import Cocoa
import ApplicationServices

// ---------- Bluetooth (IOBluetooth private prefs API) ----------

typealias BtGetFn = @convention(c) () -> Int32
typealias BtSetFn = @convention(c) (Int32) -> Int32

func btFuncs() -> (BtGetFn, BtSetFn)? {
    guard let h = dlopen(
        "/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth",
        RTLD_NOW
    ) else { return nil }
    guard let gs = dlsym(h, "IOBluetoothPreferenceGetControllerPowerState"),
          let ss = dlsym(h, "IOBluetoothPreferenceSetControllerPowerState")
    else { return nil }
    return (
        unsafeBitCast(gs, to: BtGetFn.self),
        unsafeBitCast(ss, to: BtSetFn.self)
    )
}

func cmdBt(_ args: [String]) -> Int32 {
    guard let (get, set) = btFuncs() else { print("unsupported"); return 3 }
    if args.count > 2 && args[2] == "set" {
        let v = args.count > 3 ? (Int32(args[3]) ?? -1) : -1
        guard v == 0 || v == 1 else { print("usage: bt-set <0|1>"); return 2 }
        let rc = set(v)
        print(rc == 0 ? "ok" : "err:\(rc)")
        return rc == 0 ? 0 : 1
    }
    print(get() == 1 ? "on" : "off")
    return 0
}

// ---------- Keyboard input sources (Carbon HIToolbox TIS) ----------

func tisPropStr(_ src: TISInputSource, _ key: CFString) -> String? {
    guard let p = TISGetInputSourceProperty(src, key) else { return nil }
    return Unmanaged<CFTypeRef>.fromOpaque(p).takeUnretainedValue() as? String
}

func tisPropBool(_ src: TISInputSource, _ key: CFString) -> Bool {
    guard let p = TISGetInputSourceProperty(src, key) else { return false }
    return Unmanaged<CFBoolean>.fromOpaque(p).takeUnretainedValue() == kCFBooleanTrue
}

func keyboardSources() -> [TISInputSource] {
    let props: [String: Any] = [
        kTISPropertyInputSourceCategory as String:
            kTISCategoryKeyboardInputSource as String,
    ]
    guard let all = TISCreateInputSourceList(props as CFDictionary, false)?
        .takeRetainedValue() as? [TISInputSource]
    else { return [] }
    return all.filter { src in
        tisPropBool(src, kTISPropertyInputSourceIsSelectCapable)
            && tisPropStr(src, kTISPropertyInputSourceType)
                != "KeyboardInputMethodMode"
    }
}

func cmdKbd(_ args: [String]) -> Int32 {
    let sources = keyboardSources()
    if args.count > 2 && args[2] == "next" {
        guard let cur = TISCopyCurrentKeyboardInputSource()?
            .takeRetainedValue(),
            let curId = tisPropStr(cur, kTISPropertyInputSourceID),
            let idx = sources.firstIndex(where: {
                tisPropStr($0, kTISPropertyInputSourceID) == curId
            })
        else { print("[]"); return 1 }
        let next = sources[(idx + 1) % sources.count]
        let st = TISSelectInputSource(next)
        print(st == noErr ? "ok" : "err:\(st)")
        return st == noErr ? 0 : 1
    }
    // JSON array: [{"name","id","current"}]
    var curId: String? = nil
    if let cur = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue() {
        curId = tisPropStr(cur, kTISPropertyInputSourceID)
    }
    var rows: [[String: Any]] = []
    for src in sources {
        rows.append([
            "name": tisPropStr(src, kTISPropertyLocalizedName) ?? "?",
            "id": tisPropStr(src, kTISPropertyInputSourceID) ?? "?",
            "current": tisPropStr(src, kTISPropertyInputSourceID) == curId,
        ])
    }
    if let data = try? JSONSerialization.data(withJSONObject: rows),
       let s = String(data: data, encoding: .utf8) {
        print(s)
    } else {
        print("[]")
    }
    return 0
}

// ---------- Display brightness (private DisplayServices framework) ----------

typealias BriGetFn = @convention(c) (
    CGDirectDisplayID, UnsafeMutablePointer<Float>
) -> Int32
typealias BriSetFn = @convention(c) (CGDirectDisplayID, Float) -> Int32

func briFuncs() -> (BriGetFn, BriSetFn, [CGDirectDisplayID])? {
    guard let h = dlopen(
        "/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices",
        RTLD_NOW
    ), let gs = dlsym(h, "DisplayServicesGetBrightness"),
        let ss = dlsym(h, "DisplayServicesSetBrightness")
    else { return nil }
    var count: UInt32 = 0
    CGGetActiveDisplayList(0, nil, &count)
    var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
    CGGetActiveDisplayList(count, &ids, nil)
    return (
        unsafeBitCast(gs, to: BriGetFn.self),
        unsafeBitCast(ss, to: BriSetFn.self),
        ids
    )
}

func cmdBri(_ args: [String]) -> Int32 {
    guard let (get, set, ids) = briFuncs() else {
        print("unsupported"); return 3
    }
    if args.count > 2 && args[2] == "set" {
        guard let pct = Int(args.count > 3 ? args[3] : ""),
              (0...100).contains(pct)
        else { print("usage: bri-set <0-100>"); return 2 }
        let v = Float(pct) / 100.0
        var ok = false
        for id in ids {
            var b: Float = 0
            if get(id, &b) == 0 && set(id, v) == 0 { ok = true }
        }
        print(ok ? "ok" : "err")
        return ok ? 0 : 1
    }
    // Report the brightest active display's level as a percent.
    var best = -1
    for id in ids {
        var b: Float = 0
        if get(id, &b) == 0 {
            best = max(best, Int((b * 100).rounded()))
        }
    }
    print(best >= 0 ? "\(best)" : "unsupported")
    return best >= 0 ? 0 : 3
}

// ---------- Disk capacity (APFS purgeable space) ----------

func cmdDisk(_ args: [String]) -> Int32 {
    let url = URL(fileURLWithPath: "/")
    let keys: Set<URLResourceKey> = [
        .volumeAvailableCapacityKey,
        .volumeAvailableCapacityForImportantUsageKey,
    ]
    guard let values = try? url.resourceValues(forKeys: keys),
          let avail = values.volumeAvailableCapacity,
          let imp = values.volumeAvailableCapacityForImportantUsage
    else { print("unsupported"); return 3 }
    let purgeable = max(Int64(0), Int64(imp) - Int64(avail))
    print("\(purgeable)\t\(avail)\t\(imp)")
    return 0
}

// ---------- Workspaces (window capture / restore) ----------
// Coordinates are Quartz global display space: origin at the top-left of the
// main display, y growing downward — the same space CGWindowList bounds and
// CGDisplayBounds use, and the space AX position/size attributes expect.

func wsJson(_ obj: Any) -> String {
    guard let d = try? JSONSerialization.data(withJSONObject: obj),
          let s = String(data: d, encoding: .utf8)
    else { return "{}" }
    return s
}

func cmdWsPerm(_ args: [String]) -> Int32 {
    print(AXIsProcessTrusted() ? "trusted" : "untrusted")
    return 0
}

// NSScreen frames/visibleFrames are Cocoa bottom-left-origin; convert a rect
// to Quartz top-left global coords by flipping y around the main display
// height. x and height are unaffected.
func wsCocoaToQuartz(_ r: CGRect) -> CGRect {
    let mainH = NSScreen.main?.frame.height ?? 0
    return CGRect(
        x: r.origin.x,
        y: mainH - r.origin.y - r.height,
        width: r.width,
        height: r.height
    )
}

func wsScreens() -> [[String: Any]] {
    NSScreen.screens.map { s in
        let id = s.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")]
            as? CGDirectDisplayID ?? 0
        let frame = wsCocoaToQuartz(s.frame)
        let vis = wsCocoaToQuartz(s.visibleFrame)
        return [
            "id": Int(id),
            "name": s.localizedName,
            "x": frame.origin.x, "y": frame.origin.y,
            "w": frame.width, "h": frame.height,
            "vx": vis.origin.x, "vy": vis.origin.y,
            "vw": vis.width, "vh": vis.height,
        ]
    }
}

func cmdWsList(_ args: [String]) -> Int32 {
    var windows: [[String: Any]] = []
    if let list = CGWindowListCopyWindowInfo(
        [.optionOnScreenOnly], kCGNullWindowID
    ) as? [[String: Any]] {
        for info in list {
            guard let pid = info[kCGWindowOwnerPID as String] as? pid_t,
                  pid != getpid(),
                  let layer = info[kCGWindowLayer as String] as? Int,
                  layer == 0,
                  let b = info[kCGWindowBounds as String] as? [String: CGFloat],
                  let app = NSRunningApplication(processIdentifier: pid)?
                      .bundleIdentifier
            else { continue }
            windows.append([
                "pid": Int(pid),
                "app": app,
                "title": info[kCGWindowName as String] as? String ?? "",
                "x": b["X"] ?? 0, "y": b["Y"] ?? 0,
                "w": b["Width"] ?? 0, "h": b["Height"] ?? 0,
            ])
        }
    }
    print(wsJson(["screens": wsScreens(), "windows": windows]))
    return 0
}

// ---------- AX window restore ----------

func axApp(_ pid: pid_t) -> AXUIElement {
    AXUIElementCreateApplication(pid)
}

func axWindows(_ pid: pid_t) -> [AXUIElement] {
    var v: CFTypeRef?
    guard AXUIElementCopyAttributeValue(
        axApp(pid), kAXWindowsAttribute as CFString, &v
    ) == .success, let ws = v as? [AXUIElement] else { return [] }
    return ws
}

func axTitle(_ w: AXUIElement) -> String? {
    var v: CFTypeRef?
    guard AXUIElementCopyAttributeValue(
        w, kAXTitleAttribute as CFString, &v
    ) == .success else { return nil }
    return v as? String
}

func axSetFrame(_ w: AXUIElement, x: Double, y: Double,
                wdt: Double, hgt: Double) -> Bool {
    var p = CGPoint(x: x, y: y)
    var s = CGSize(width: wdt, height: hgt)
    guard let pv = AXValueCreate(.cgPoint, &p),
          let sv = AXValueCreate(.cgSize, &s)
    else { return false }
    let pos = AXUIElementSetAttributeValue(
        w, kAXPositionAttribute as CFString, pv)
    let siz = AXUIElementSetAttributeValue(
        w, kAXSizeAttribute as CFString, sv)
    return pos == .success && siz == .success
}

func runningPID(_ bundleID: String) -> pid_t? {
    NSWorkspace.shared.runningApplications
        .first { $0.bundleIdentifier == bundleID }?.processIdentifier
}

func cmdWsRestore(_ args: [String]) -> Int32 {
    guard args.count > 2,
          let data = FileManager.default.contents(atPath: args[2]),
          let plan = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          let targets = plan["targets"] as? [[String: Any]]
    else { print("{\"error\":\"bad plan\"}"); return 2 }

    var launched: [String] = []
    var failedLaunch: [String] = []
    var placed = 0
    var failed = 0

    let grouped = Dictionary(grouping: targets) { $0["app"] as? String ?? "" }
    for (app, rules) in grouped where !app.isEmpty {
        var pid = runningPID(app)
        let wasRunning = pid != nil
        if pid == nil,
           let url = NSWorkspace.shared
               .urlForApplication(withBundleIdentifier: app)
        {
            let cfg = NSWorkspace.OpenConfiguration()
            cfg.activates = false
            NSWorkspace.shared.openApplication(at: url, configuration: cfg)
            let deadline = Date().addingTimeInterval(10)
            while Date() < deadline, pid == nil {
                usleep(200_000)
                pid = runningPID(app)
            }
        }
        guard let pid else {
            failedLaunch.append(app)
            failed += rules.count
            continue
        }
        if !wasRunning {
            launched.append(app)
        }
        usleep(300_000) // let windows appear
        let axw = axWindows(pid)
        guard !axw.isEmpty else {
            failed += rules.count
            continue
        }
        for rule in rules {
            let title = rule["title"] as? String ?? ""
            let win: AXUIElement? = {
                if !title.isEmpty,
                   let m = axw.first(where: { axTitle($0) == title })
                { return m }
                return axw.first
            }()
            guard let win,
                  let x = rule["x"] as? Double,
                  let y = rule["y"] as? Double,
                  let w = rule["w"] as? Double,
                  let h = rule["h"] as? Double,
                  axSetFrame(win, x: x, y: y, wdt: w, hgt: h)
            else { failed += 1; continue }
            placed += 1
        }
    }
    print(wsJson([
        "launched": launched, "failed_launch": failedLaunch,
        "placed": placed, "failed": failed,
    ]))
    return 0
}

// ---------- dispatch ----------

let a = CommandLine.arguments
guard a.count > 1 else { exit(2) }
let code: Int32
switch a[1] {
case "bt": code = cmdBt(a)
case "kbd": code = cmdKbd(a)
case "bri": code = cmdBri(a)
case "disk": code = cmdDisk(a)
case "ws-perm": code = cmdWsPerm(a)
case "ws-list": code = cmdWsList(a)
case "ws-restore": code = cmdWsRestore(a)
default: code = 2
}
exit(code)
