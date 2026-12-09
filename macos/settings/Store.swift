// 화면이 보는 상태. 저장은 한 줄로 세워 백그라운드에서 하고 결과만 메인에서 반영한다(#1106).
// 조작한 값은 저장이 끝나기를 기다리지 않고 바로 화면 값(schema)에 넣는다(낙관적 갱신).
// 그래서 저장이 끝나도 화면을 서버 값으로 다시 만들지 않는다(끄는 중인 밀대가 튀지 않는다). 실패했을 때만 마지막으로 성공한 값으로 되돌린다
import Foundation
import SwiftUI

@MainActor
final class SettingsStore: ObservableObject {
    @Published var schema: Schema?
    /// 마지막 저장·읽기 실패의 표준 오류 글(창 아래에 알림 띠로 보인다)
    @Published var error: String?
    /// 올릴 때마다 항목 조작 상태(밀대 위치·입력 중 글)를 화면 값으로 다시 만든다. 저장이 실패했거나 "기본으로"를 눌렀을 때
    @Published var revision = 0
    /// 아직 저장하지 않은, 끄는 중인 값(미리보기가 바로 따라가게). 저장 대기열에 들어가면 지운다
    @Published private(set) var live: [String: String] = [:]

    /// 마지막으로 저장에 성공한(또는 처음 읽은) 상태. 실패하면 그 키를 이 값으로 되돌린다
    private var confirmed: Schema?
    private var queue: SaveQueue!

    /// 개발용: KKAEBI_SETTINGS_FIXTURE=JSON 경로. 깨비를 부르지 않고 이 파일로 창을 그리고, 저장은 메모리에서만 한다.
    /// 값이 "fail"이면 실패를 흉내 내 알림 띠와 되돌림을 볼 수 있다
    private let fixture: String? = {
        let v = ProcessInfo.processInfo.environment["KKAEBI_SETTINGS_FIXTURE"]
        return (v?.isEmpty ?? true) ? nil : v
    }()

    init() {
        let isFixture = fixture != nil
        queue = SaveQueue(
            saver: { key, value, done in
                if isFixture {
                    done(value == "fail" ? SettingsError("시험용 실패입니다: \(key)") : nil)
                    return
                }
                DispatchQueue.global().async {
                    let err = Runner.save(key: key, value: value)
                    DispatchQueue.main.async { done(err) }
                }
            },
            onFinish: { [weak self] outcome in
                MainActor.assumeIsolated { self?.finished(outcome) }
            })
    }

    func load() {
        if let fixture {
            guard schema == nil else { return }
            do {
                schema = try Schema.parse(Data(contentsOf: URL(fileURLWithPath: fixture)))
                confirmed = schema
            } catch {
                self.error = "시험용 파일을 읽지 못했습니다: \(error.localizedDescription)"
            }
            return
        }
        Task {
            let r = await Task.detached { Runner.loadSchema() }.value
            switch r {
            case .success(let s): schema = s; confirmed = s
            case .failure(let e): error = e.message
            }
            revision += 1
        }
    }

    /// 지금 화면의 값: 끄는 중인 값이 있으면 그것, 아니면 항목 값. 항목이 없으면 nil
    func effective(_ key: String) -> String? {
        if let v = live[key] { return v }
        return item(key)?.value
    }

    func item(_ key: String) -> Item? {
        schema?.groups.lazy.flatMap(\.items).first { $0.key == key }
    }

    /// 아직 저장하지 않은 값을 미리보기에만 알린다(밀대를 끄는 동안)
    func preview(_ key: String, _ value: String) {
        live[key] = value
    }

    /// value가 nil이면 기본값으로. 화면 값을 바로 바꾸고 저장 줄에 넣는다(같은 키의 대기 값은 마지막 것만 남는다)
    func save(_ key: String, _ value: String?) {
        live[key] = nil
        mutate(key) { item in
            item.set = value != nil
            item.value = value ?? item.defaultValue
        }
        queue.enqueue(key, value)
    }

    /// "기본으로": 값을 지우고 조작 상태를 새 값으로 다시 만든다
    func reset(_ key: String) {
        save(key, nil)
        revision += 1
    }

    private func finished(_ o: SaveOutcome) {
        if let e = o.error {
            error = e.message
            live[o.key] = nil
            // 이 키를 마지막으로 성공한 값으로 되돌린다(뒤에 기다리는 새 값이 있으면 그 저장이 곧 다시 덮는다)
            if let old = confirmed?.groups.lazy.flatMap(\.items).first(where: { $0.key == o.key }) {
                mutate(o.key) { $0.set = old.set; $0.value = old.value }
            }
            revision += 1
        } else {
            if o.idle { error = nil }
            confirmed = confirmed.map { s in
                var s = s
                for gi in s.groups.indices {
                    for ii in s.groups[gi].items.indices where s.groups[gi].items[ii].key == o.key {
                        s.groups[gi].items[ii].set = o.value != nil
                        s.groups[gi].items[ii].value = o.value ?? s.groups[gi].items[ii].defaultValue
                    }
                }
                return s
            }
        }
    }

    private func mutate(_ key: String, _ f: (inout Item) -> Void) {
        guard var s = schema else { return }
        for gi in s.groups.indices {
            for ii in s.groups[gi].items.indices where s.groups[gi].items[ii].key == key {
                f(&s.groups[gi].items[ii])
            }
        }
        schema = s
    }

    /// config_path를 기본 글 편집기로 연다(`open -t`와 같은 결과). 없으면 빈 파일을 만든다
    func openConfigFile() {
        guard let path = schema?.configPath else { return }
        let url = URL(fileURLWithPath: path)
        let fm = FileManager.default
        if !fm.fileExists(atPath: path) {
            try? fm.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            fm.createFile(atPath: path, contents: nil)
        }
        let ws = NSWorkspace.shared
        if let editor = ws.urlForApplication(toOpen: .plainText) {
            ws.open([url], withApplicationAt: editor, configuration: NSWorkspace.OpenConfiguration())
        } else {
            ws.open(url)
        }
    }
}
