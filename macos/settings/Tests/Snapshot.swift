// 개발용: 창을 화면에 띄우지 않고 설정 화면을 PNG로 그린다. fixture.json을 읽는다(KKAEBI_SETTINGS_FIXTURE).
// 사용: scripts/test-macos-settings.sh --snapshot 출력.png [그룹 id] [light|dark] [검색어]
//   환경 KKAEBI_SNAPSHOT_SIZE=가로x세로(기본 900x660), KKAEBI_SNAPSHOT_SET·_LIVE="키=값;키=값", KKAEBI_SNAPSHOT_ERROR=알림 글
import AppKit
import SwiftUI

extension Array where Element == String {
    func chunk2() -> (String, String)? { count == 2 ? (self[0], self[1]) : nil }
}

@main
struct Snapshot {
    @MainActor static func main() {
        let a = CommandLine.arguments
        let out = a.count > 1 ? a[1] : "settings.png"
        let group = a.count > 2 && !a[2].isEmpty ? a[2] : nil
        let dark = a.count > 3 && a[3] == "dark"
        let query = a.count > 4 ? a[4] : ""
        var w = 900.0, h = 660.0
        if let s = ProcessInfo.processInfo.environment["KKAEBI_SNAPSHOT_SIZE"] {
            let p = s.split(separator: "x").compactMap { Double($0) }
            if p.count == 2 { (w, h) = (p[0], p[1]) }
        }
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        app.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        let store = SettingsStore()
        store.load()
        // 조작을 흉내 낸다: KKAEBI_SNAPSHOT_SET="키=값;키=값"(저장 줄과 낙관적 갱신을 지나간다), KKAEBI_SNAPSHOT_LIVE는 끄는 중인 값만
        for pair in (ProcessInfo.processInfo.environment["KKAEBI_SNAPSHOT_SET"] ?? "").split(separator: ";") {
            if let (k, v) = pair.split(separator: "=", maxSplits: 1).map(String.init).chunk2() { store.save(k, v) }
        }
        for pair in (ProcessInfo.processInfo.environment["KKAEBI_SNAPSHOT_LIVE"] ?? "").split(separator: ";") {
            if let (k, v) = pair.split(separator: "=", maxSplits: 1).map(String.init).chunk2() { store.preview(k, v) }
        }
        if let e = ProcessInfo.processInfo.environment["KKAEBI_SNAPSHOT_ERROR"] { store.error = e }
        let host = NSHostingView(rootView: SettingsView(store: store, selection: group, query: query, flatLayout: true).frame(width: w, height: h))
        let win = NSWindow(contentRect: NSRect(x: 0, y: 0, width: w, height: h), styleMask: [.titled, .fullSizeContentView], backing: .buffered, defer: false)
        win.appearance = app.appearance
        win.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.8))
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { print("그리지 못했습니다"); exit(1) }
        host.cacheDisplay(in: host.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: out))
        print("그렸습니다: \(out)")
    }
}
