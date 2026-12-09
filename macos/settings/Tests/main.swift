// 시험: swiftc Schema.swift SaveQueue.swift Runner.swift Tests/main.swift 로 빌드해 fixture.json 경로를 인자로 실행한다(scripts/test-macos-settings.sh)
import Foundation

var failed = 0
func check(_ ok: Bool, _ what: String) {
    if !ok { failed += 1; print("실패: \(what)") }
}

let path = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "macos/settings/fixture.json"
do {
    let s = try Schema.parse(Data(contentsOf: URL(fileURLWithPath: path)))
    check(s.version == 1, "version")
    check(s.configPath == "/home/user/.config/kkaebi/config", "config_path")
    check(s.groups.count == 4, "그룹 4개")
    let items = s.groups.flatMap(\.items)
    check(items.count == 13, "항목 13개")
    let size = items.first { $0.key == "font-size" }!
    check(size.kind == .number && size.min == 6 && size.max == 72 && size.step == 0.5, "number 범위")
    check(size.value == "15" && size.defaultValue == "13" && size.set, "value·default·set")
    check(items.first { $0.key == "font-family" }!.options.count == 5, "font 옵션")
    let hangul = items.first { $0.key == hangulFontKey }!
    check(hangul.kind == .font && hangul.options.first?.value == "" && hangul.options.first?.title == "자동(Pretendard)" && hangul.options[1].value == "Pretendard", "한글 글꼴 항목")
    check(items.first { $0.key == "font-thicken" }!.kind == .bool, "bool")
    check(items.first { $0.key == "theme" }!.kind == .theme, "theme")
    let themeOpts = items.first { $0.key == "theme" }!.options
    check(themeOpts.count == 15 && themeOpts[0].colors == nil && themeOpts[1].colors?.palette.count == 6, "fixture 테마 색")
    check(s.defaultThemeColors != nil && s.themeColors(named: "Nord")?.bg == "#2e3440", "fixture 기본 테마 색")
    check(themeOpts.contains { $0.colors?.isDark == false } && themeOpts.contains { $0.colors?.isDark == true }, "fixture에 밝은·어두운 테마가 둘 다 있다")
    check(items.first { $0.key == "cursor-color" }!.kind == .color, "color")
    check(items.first { $0.key == "cursor-style" }!.kind == .enum, "enum")
    check(items.first { $0.key == "future-thing" }!.kind == .string, "모르는 type은 string")
    check(s.groups[0].symbol == "textformat", "symbol")
    check(s.groups.map(\.id) == ["font", "appearance", "cursor", "window"], "그룹 id")
} catch {
    failed += 1
    print("실패: 해석 오류 \(error)")
}

// 선택 항목이 빠진 JSON도 받는다
let lean = #"{"version":1,"config_path":"/c","groups":[{"id":"a","items":[{"key":"k","type":"bool"}]}]}"#
if let s = try? Schema.parse(Data(lean.utf8)) {
    check(s.groups[0].title == "a" && s.groups[0].items[0].value == "" && !s.groups[0].items[0].set, "빠진 필드 기본값")
} else { failed += 1; print("실패: 가벼운 JSON") }
check((try? Schema.parse(Data("not json".utf8))) == nil, "깨진 JSON은 오류")

check(formatNumber(13) == "13" && formatNumber(13.5) == "13.5" && formatNumber(-2) == "-2", "formatNumber")
check(clampNumber(100, min: 6, max: 72) == 72 && clampNumber(1, min: 6, max: 72) == 6 && clampNumber(9, min: nil, max: nil) == 9, "clampNumber")
check(parseHexColor("#ff8000")! == (1, Double(0x80) / 255, 0), "parseHexColor")
check(parseHexColor("") == nil && parseHexColor("#12") == nil && parseHexColor("zzzzzz") == nil, "잘못된 색")
check(formatHexColor(1, 0.5, 0) == "#ff8000", "formatHexColor")

// MARK: 글 칸(#1142)

check(textCommit("", current: "", isSet: false) == .none, "안 적힌 값에 빈 글이면 할 일 없음")
check(textCommit("   ", current: "~/a", isSet: true) == .reset, "적힌 값을 비우면 기본값으로 되돌림")
check(textCommit(" 10% ", current: "", isSet: false) == .save("10%"), "앞뒤 공백을 뺀 글을 저장")
check(textCommit("10%", current: "10%", isSet: true) == .none, "같은 글은 다시 저장하지 않음")
check(textCommit("inherit", current: "inherit", isSet: false) == .save("inherit"), "기본값과 같아도 안 적혀 있으면 적음")
let textJSON = #"{"version":1,"config_path":"/c","groups":[{"id":"shell","title":"셸","symbol":"terminal","items":[{"key":"command","title":"실행 명령","help":"h","type":"string","default":"","value":"/bin/sh -l","set":true}]}]}"#
if let s = try? Schema.parse(Data(textJSON.utf8)), let it = s.groups.first?.items.first {
    check(it.kind == .string && it.value == "/bin/sh -l" && it.set && it.defaultValue == "", "글 항목 해석")
} else { failed += 1; print("실패: 글 항목 JSON") }

// MARK: 한글 글꼴(#1113)

check(isHangulScalar("가") && isHangulScalar("ㄱ") && isHangulScalar("\u{1100}") && isHangulScalar("힣") && isHangulScalar("\u{A960}") && isHangulScalar("\u{D7B0}"), "한글 범위 안")
check(!isHangulScalar("a") && !isHangulScalar("水") && !isHangulScalar("\u{10FF}") && !isHangulScalar("\u{E000}") , "한글 범위 밖")
let runs = splitHangulRuns("echo \"안녕하세요 깨비\" ok")
check(runs.map(\.text).joined() == "echo \"안녕하세요 깨비\" ok", "조각을 이으면 원래 글")
check(runs.filter(\.hangul).map(\.text) == ["안녕하세요", "깨비"], "한글 조각")
check(runs.count == 5 && !runs[0].hangul && runs[1].hangul && !runs[2].hangul, "한글·나머지가 번갈아")
check(splitHangulRuns("").isEmpty && splitHangulRuns("abc").count == 1 && splitHangulRuns("가나").count == 1, "빈 글·한 종류")
check(resolveHangulFamily("", installed: { $0 == "Pretendard" }) == "Pretendard", "자동: Pretendard가 있으면")
check(resolveHangulFamily("", installed: { _ in false }) == "Apple SD Gothic Neo", "자동: 없으면 Apple SD Gothic Neo")
check(resolveHangulFamily("Noto Sans KR", installed: { $0 == "Pretendard" }) == "Noto Sans KR", "고른 글꼴이 먼저")

// MARK: 테마 색(#1106)

let withColors = #"""
{"version":1,"config_path":"/c","default_theme_colors":{"bg":"#282c34","fg":"#ffffff","cursor":"#ffffff","palette":["#cc6666","#b5bd68","#f0c674","#81a2be","#b294bb","#8abeb7"]},
 "groups":[{"id":"a","items":[{"key":"theme","type":"theme","options":[{"value":"","title":"기본"},
 {"value":"Nord","title":"Nord","colors":{"bg":"#2e3440","fg":"#d8dee9","cursor":"#eceff4","palette":["#bf616a","#a3be8c","#ebcb8b","#81a1c1","#b48ead","#88c0d0"]}},
 {"value":"Light","title":"Light","colors":{"bg":"#fafafa","fg":"#222222","palette":["#ca1243","#50a14f","#c18401","#4078f2","#a626a4","#0184bc"]}}]}]}]}
"""#
if let s = try? Schema.parse(Data(withColors.utf8)) {
    let opts = s.groups[0].items[0].options
    check(opts[0].colors == nil, "기본 항목에는 색이 없다")
    check(opts[1].colors?.bg == "#2e3440" && opts[1].colors?.cursor == "#eceff4" && opts[1].colors?.palette.count == 6, "테마 색 해석")
    check(opts[2].colors?.cursor == nil, "커서 색은 없을 수 있다")
    check(s.defaultThemeColors?.bg == "#282c34", "기본 테마 색")
    check(opts[1].colors?.isDark == true && opts[2].colors?.isDark == false, "바탕 밝기로 어두움·밝음")
    check(s.themeColors(named: "Nord")?.fg == "#d8dee9" && s.themeColors(named: "")?.bg == "#282c34" && s.themeColors(named: "없음") == nil, "이름으로 색 찾기")
    // #1141: 미리보기는 짝 테마 값에서 지금 모양 쪽 이름의 색을 쓴다(값 글 그대로 찾으면 없어 기본 색이 나왔다)
    let pairValue = "light:Light,dark:Nord"
    check(s.themeColors(value: pairValue, dark: false)?.bg == "#fafafa" && s.themeColors(value: pairValue, dark: true)?.bg == "#2e3440", "짝 테마 값의 모양별 미리보기 색")
    check(s.themeColors(value: "Nord", dark: false)?.bg == "#2e3440" && s.themeColors(value: "", dark: true)?.bg == "#282c34", "단일·빈 값의 미리보기 색")
} else { failed += 1; print("실패: 색이 든 JSON") }
// 색이 없는 옛 JSON도 받는다(위 lean·fixture), 모양이 어긋난 색은 그 색만 버린다
let badColors = #"{"version":1,"config_path":"/c","groups":[{"id":"a","items":[{"key":"theme","type":"theme","options":[{"value":"x","title":"x","colors":{"bg":3}}]}]}]}"#
if let s = try? Schema.parse(Data(badColors.utf8)) {
    check(s.groups[0].items[0].options[0].colors == nil && s.defaultThemeColors == nil, "어긋난 색은 없는 것으로")
} else { failed += 1; print("실패: 어긋난 색 JSON이 오류가 됨") }

// MARK: 저장 줄 세우기(#1106)

/// 저장기를 흉내 낸다: 시작한 저장을 모아 두고 시험이 끝나는 차례를 정한다
final class FakeSaver {
    var started: [(key: String, value: String?, done: (SettingsError?) -> Void)] = []
    var running = 0
    var maxRunning = 0
    func save(_ key: String, _ value: String?, _ done: @escaping (SettingsError?) -> Void) {
        running += 1
        maxRunning = max(maxRunning, running)
        started.append((key, value, { [unowned self] e in running -= 1; done(e) }))
    }
    var names: [String] { started.map { "\($0.key)=\($0.value ?? "nil")" } }
}

do {
    let fake = FakeSaver()
    var outcomes: [SaveOutcome] = []
    let q = SaveQueue(saver: fake.save) { outcomes.append($0) }
    q.enqueue("a", "1")
    check(fake.names == ["a=1"], "첫 저장은 바로 시작")
    q.enqueue("a", "2"); q.enqueue("a", "3")
    check(fake.names == ["a=1"], "도는 동안 같은 키의 새 값은 기다린다")
    fake.started[0].done(nil)
    check(fake.names == ["a=1", "a=3"], "기다린 것은 마지막 값만 저장: \(fake.names)")
    check(outcomes.count == 1 && outcomes[0].key == "a" && outcomes[0].value == "1" && !outcomes[0].idle, "첫 저장 결과는 아직 한가하지 않음")
    fake.started[1].done(nil)
    check(outcomes.count == 2 && outcomes[1].idle && q.isIdle, "다 끝나면 한가함")
    check(fake.maxRunning == 1, "동시에 하나만 돈다")
}
do {
    let fake = FakeSaver()
    let q = SaveQueue(saver: fake.save) { _ in }
    q.enqueue("a", "1")
    q.enqueue("b", "5"); q.enqueue("a", "2"); q.enqueue("b", "6")
    fake.started[0].done(nil)
    fake.started[1].done(nil)
    fake.started[2].done(nil)
    check(fake.names == ["a=1", "b=6", "a=2"], "키마다 최신 값만, 기다린 차례대로: \(fake.names)")
    check(q.isIdle && fake.maxRunning == 1, "끝남")
}
do {
    let fake = FakeSaver()
    let q = SaveQueue(saver: fake.save) { _ in }
    q.enqueue("a", "1"); q.enqueue("a", "2"); q.enqueue("a", nil)
    fake.started[0].done(nil)
    check(fake.names == ["a=1", "a=nil"], "기본으로 되돌림(nil)이 앞선 값을 이긴다: \(fake.names)")
    fake.started[1].done(nil)
}
do {
    let fake = FakeSaver()
    var outcomes: [SaveOutcome] = []
    let q = SaveQueue(saver: fake.save) { outcomes.append($0) }
    q.enqueue("a", "1"); q.enqueue("a", "2")
    fake.started[0].done(SettingsError("실패"))
    check(outcomes[0].error == SettingsError("실패"), "실패가 결과에 실림")
    check(fake.names == ["a=1", "a=2"], "실패해도 기다린 새 값은 이어서 저장")
    fake.started[1].done(nil)
    check(outcomes[1].error == nil && outcomes[1].idle, "새 값은 성공")
    q.enqueue("a", "7")
    check(fake.names.last == "a=7", "한가해진 뒤의 저장은 바로 시작")
}

// MARK: 간격·멈춤(#1106)

final class FakeScheduler: Scheduler {
    var now: Double = 0
    var tasks: [(id: Int, at: Double, block: () -> Void)] = []
    var nextID = 0
    func after(_ delay: Double, _ block: @escaping () -> Void) -> () -> Void {
        nextID += 1
        let id = nextID
        tasks.append((id, now + delay, block))
        return { [unowned self] in tasks.removeAll { $0.id == id } }
    }
    func advance(to t: Double) {
        while let next = tasks.filter({ $0.at <= t }).min(by: { $0.at < $1.at }) {
            tasks.removeAll { $0.id == next.id }
            now = next.at
            next.block()
        }
        now = t
    }
}

do {
    let clock = FakeScheduler()
    var got: [Int] = []
    let t = Throttle<Int>(interval: 0.1, scheduler: clock) { got.append($0) }
    t.push(1)
    check(got == [1], "밀대는 처음 값을 바로 저장")
    clock.advance(to: 0.02); t.push(2)
    clock.advance(to: 0.05); t.push(3)
    check(got == [1], "간격 안의 값은 기다림")
    clock.advance(to: 0.1)
    check(got == [1, 3], "간격이 지나면 마지막 값 하나: \(got)")
    clock.advance(to: 0.15); t.push(4)
    check(got == [1, 3], "방금 저장했으니 다음 간격까지 기다림")
    clock.advance(to: 0.2)
    check(got == [1, 3, 4], "다음 간격에 저장")
    clock.advance(to: 0.5)
    check(got == [1, 3, 4], "더 보낼 것이 없으면 조용")
    clock.advance(to: 0.6); t.push(5)
    check(got == [1, 3, 4, 5], "오래 쉰 뒤의 값은 바로 저장")
}
do {
    let clock = FakeScheduler()
    var got: [Int] = []
    let t = Throttle<Int>(interval: 0.1, scheduler: clock) { got.append($0) }
    t.push(1); clock.advance(to: 0.03); t.push(2)
    t.flush()
    check(got == [1, 2], "놓을 때(flush) 마지막 값은 바로 저장")
    clock.advance(to: 1)
    check(got == [1, 2], "flush 뒤 늦은 타이머가 또 저장하지 않음")
    t.flush()
    check(got == [1, 2], "같은 값은 다시 저장하지 않음")
    t.push(2)
    check(got == [1, 2], "방금 저장한 값과 같은 값도 건너뜀")
}
do {
    let clock = FakeScheduler()
    var got: [String] = []
    let d = Debounce<String>(delay: 0.15, scheduler: clock) { got.append($0) }
    d.push("a"); clock.advance(to: 0.1); d.push("b"); clock.advance(to: 0.2)
    check(got == [], "멈추기 전에는 저장 안 함")
    clock.advance(to: 0.25)
    check(got == ["b"], "멈춘 뒤 마지막 값 하나: \(got)")
    d.push("c"); d.flush()
    check(got == ["b", "c"], "flush는 바로 저장")
    clock.advance(to: 5)
    check(got == ["b", "c"], "flush 뒤 타이머는 취소됨")
}

// MARK: 짝 테마(#1141)

do {
    let pair = "light:Nord Light,dark:Dracula"
    check(ThemePair.isSplit(pair) && !ThemePair.isSplit("Nord") && !ThemePair.isSplit("") && !ThemePair.isSplit("light:Nord"), "짝 판정: 둘 다 있어야 짝")
    check(ThemePair.name(pair, dark: false) == "Nord Light" && ThemePair.name(pair, dark: true) == "Dracula", "짝에서 모양별 이름")
    check(ThemePair.name("Nord", dark: true) == "Nord" && ThemePair.name("", dark: false) == "", "단일·빈 값")
    check(ThemePair.name("light:Nord", dark: true) == "Nord" && ThemePair.name("dark:Dracula", dark: false) == "Dracula", "한쪽만 있으면 그 이름을 두 모양에 쓴다")
    // 콜론이 든 이름
    let colon = "light:Analog Heartbeat: Phosphor,dark:Neon Raincheck: After Hours"
    check(ThemePair.isSplit(colon) && ThemePair.name(colon, dark: false) == "Analog Heartbeat: Phosphor" && ThemePair.name(colon, dark: true) == "Neon Raincheck: After Hours", "콜론이 든 이름")
    check(!ThemePair.isSplit("Analog Heartbeat: Phosphor") && ThemePair.name("Analog Heartbeat: Phosphor", dark: true) == "Analog Heartbeat: Phosphor", "콜론이 든 단일 이름")
    check(ThemePair.value(light: "A: x", dark: "B") == "light:A: x,dark:B" && ThemePair.name(ThemePair.value(light: "A: x", dark: "B"), dark: false) == "A: x", "쓰고 다시 읽으면 같다")
    // 켜기·끄기
    check(ThemePair.expand("Nord", systemDark: true) == "light:Nord,dark:Nord", "켜면 지금 테마를 양쪽에")
    check(ThemePair.expand("", systemDark: true) == nil, "테마를 안 골랐으면 켜도 쓸 것이 없다")
    check(ThemePair.collapse(pair, systemDark: true) == "Dracula" && ThemePair.collapse(pair, systemDark: false) == "Nord Light", "끄면 지금 시스템 모양 쪽만 남긴다")
    check(ThemePair.collapse("Nord", systemDark: true) == "Nord", "단일은 그대로")
    // 한쪽 고르기
    check(ThemePair.choose(pair, side: .light, name: "Solarized Light") == "light:Solarized Light,dark:Dracula", "밝을 때만 바꾼다")
    check(ThemePair.choose(pair, side: .dark, name: "Nord") == "light:Nord Light,dark:Nord", "어두울 때만 바꾼다")
    check(ThemePair.choose("Nord", side: .dark, name: "Dracula") == "light:Nord,dark:Dracula", "짝이 아니면 다른 쪽은 지금 테마로")
    check(ThemePair.choose("", side: .light, name: "Nord") == "light:Nord,dark:Nord", "빈 값이면 고른 이름으로 양쪽")
    check(ThemePair.choose("light:Nord", side: .dark, name: "Dracula") == "light:Nord,dark:Dracula", "한쪽만 적힌 값도 채운다")
}

// MARK: 실행 중인 깨비에 알리기(#1106)

do {
    var calls: [[String]] = []
    Runner.reload(btctl: "/x/btctl", socket: "/s") { _, args, _ in
        calls.append(args)
        return RunResult(status: 0, out: Data(), err: "")
    }
    check(calls == [["reload-config", "--quiet"]], "조용히 다시 읽기를 한 번만: \(calls)")
    calls = []
    Runner.reload(btctl: "/x/btctl", socket: "/s") { _, args, _ in
        calls.append(args)
        return RunResult(status: args.contains("--quiet") ? 2 : 0, out: Data(), err: "unexpected argument")
    }
    check(calls == [["reload-config", "--quiet"], ["reload-config"]], "옛 btctl이 --quiet를 모르면 인자 없이 한 번 더: \(calls)")
    calls = []
    Runner.reload(btctl: "/x/btctl", socket: "/s") { _, args, _ in
        calls.append(args)
        return RunResult(status: 1, out: Data(), err: "")
    }
    check(calls.count == 2, "둘 다 실패해도 두 번에서 멈춤")
}

// MARK: 숫자 칸 너비(#1142): 스크롤백(최대 500,000,000)처럼 큰 수도 잘리지 않는다
check(numberFieldWidth(maxValue: 72) == 64 && numberFieldWidth(maxValue: nil) == 64, "작은 수는 예전 너비")
check(numberFieldWidth(maxValue: 500_000_000) >= 11 * 8 + 16, "아홉 자리 수와 쉼표가 들어가는 너비")
check(numberFieldWidth(maxValue: 500_000_000) > numberFieldWidth(maxValue: 100_000), "자릿수가 많으면 넓다")

print(failed == 0 ? "모두 통과" : "\(failed)건 실패")
exit(failed == 0 ? 0 : 1)
