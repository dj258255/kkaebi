// +settings-schema JSON의 해석(계약 version 1). Foundation만 쓴다: 시험 실행 파일도 이 파일을 그대로 빌드한다.
import Foundation

enum ItemKind: String {
    case bool, number, `enum`, string, color, font, theme
}

/// 테마 하나의 미리보기 색(`#rrggbb`). 팔레트는 ANSI 1~6번(빨강·초록·노랑·파랑·자홍·청록)
struct ThemeColors: Codable, Hashable {
    var bg: String
    var fg: String
    var cursor: String?
    var palette: [String]

    /// 바탕이 어두운가(상대 휘도 0.18 밑). 전체/어두움/밝음 거르기에 쓴다
    var isDark: Bool {
        guard let (r, g, b) = parseHexColor(bg) else { return true }
        func lin(_ c: Double) -> Double { c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4) }
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) < 0.18
    }
}

struct Option: Codable, Hashable {
    var value: String
    var title: String
    /// 테마 항목에만 있다(없거나 모양이 어긋나면 nil: 색 없는 옛 JSON도 받는다)
    var colors: ThemeColors?

    enum CodingKeys: String, CodingKey { case value, title, colors }

    init(value: String, title: String, colors: ThemeColors? = nil) {
        self.value = value
        self.title = title
        self.colors = colors
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        value = try c.decode(String.self, forKey: .value)
        title = try c.decode(String.self, forKey: .title)
        colors = try? c.decodeIfPresent(ThemeColors.self, forKey: .colors)
    }
}

struct Item: Codable, Identifiable, Equatable {
    var key: String
    var title: String
    var help: String
    /// 계약의 type 글. 모르는 값은 `kind`에서 string으로 본다
    var type: String
    var min: Double?
    var max: Double?
    var step: Double?
    var defaultValue: String
    var value: String
    var set: Bool
    var options: [Option]

    var id: String { key }
    var kind: ItemKind { ItemKind(rawValue: type) ?? .string }

    enum CodingKeys: String, CodingKey {
        case key, title, help, type, min, max, step, options, value, set
        case defaultValue = "default"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        key = try c.decode(String.self, forKey: .key)
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? key
        help = try c.decodeIfPresent(String.self, forKey: .help) ?? ""
        type = try c.decodeIfPresent(String.self, forKey: .type) ?? "string"
        min = try c.decodeIfPresent(Double.self, forKey: .min)
        max = try c.decodeIfPresent(Double.self, forKey: .max)
        step = try c.decodeIfPresent(Double.self, forKey: .step)
        defaultValue = try c.decodeIfPresent(String.self, forKey: .defaultValue) ?? ""
        value = try c.decodeIfPresent(String.self, forKey: .value) ?? ""
        set = try c.decodeIfPresent(Bool.self, forKey: .set) ?? false
        options = try c.decodeIfPresent([Option].self, forKey: .options) ?? []
    }

    init(key: String, title: String, help: String = "", type: String, defaultValue: String = "", value: String = "", set: Bool = false) {
        self.key = key
        self.title = title
        self.help = help
        self.type = type
        self.defaultValue = defaultValue
        self.value = value
        self.set = set
        self.options = []
    }
}

struct Group: Codable, Identifiable, Equatable {
    var id: String
    var title: String
    var symbol: String
    var items: [Item]

    enum CodingKeys: String, CodingKey { case id, title, symbol, items }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        title = try c.decodeIfPresent(String.self, forKey: .title) ?? id
        symbol = try c.decodeIfPresent(String.self, forKey: .symbol) ?? "gearshape"
        items = try c.decodeIfPresent([Item].self, forKey: .items) ?? []
    }
}

struct Schema: Codable, Equatable {
    var version: Int
    var configPath: String
    var groups: [Group]
    /// 기본 테마(`theme`를 비웠을 때)의 색. 옛 JSON에는 없다
    var defaultThemeColors: ThemeColors?

    enum CodingKeys: String, CodingKey {
        case version, groups
        case configPath = "config_path"
        case defaultThemeColors = "default_theme_colors"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decode(Int.self, forKey: .version)
        configPath = try c.decode(String.self, forKey: .configPath)
        groups = try c.decode([Group].self, forKey: .groups)
        defaultThemeColors = try? c.decodeIfPresent(ThemeColors.self, forKey: .defaultThemeColors)
    }

    /// 설정 값(`theme = …`)의 색. 짝 테마(`light:A,dark:B`)면 그 모양 쪽 이름의 색이다. 미리보기가 쓴다(#1141)
    func themeColors(value: String, dark: Bool) -> ThemeColors? {
        themeColors(named: ThemePair.name(value, dark: dark))
    }

    /// 테마 이름의 색. 이름이 비면 기본 테마 색, 목록에 없거나 색이 없으면 nil
    func themeColors(named name: String) -> ThemeColors? {
        if name.isEmpty { return defaultThemeColors }
        for g in groups { for i in g.items where i.kind == .theme {
            if let o = i.options.first(where: { $0.value == name }) { return o.colors }
        } }
        return nil
    }

    static func parse(_ data: Data) throws -> Schema {
        try JSONDecoder().decode(Schema.self, from: data)
    }
}

/// 설정 파일 문법의 숫자 글. 정수면 소수점 없이("13"), 아니면 짧게("13.5")
func formatNumber(_ d: Double) -> String {
    if d == d.rounded(), abs(d) < 1e15 { return String(Int64(d)) }
    return String(d)
}

/// 글 칸에서 입력을 마쳤을 때(Enter·초점 잃음) 할 일(#1142)
enum TextCommit: Equatable {
    case none
    case save(String)
    /// 빈 글: 설정 파일에서 줄을 지워 기본값으로 돌린다("기본으로" 단추와 같다)
    case reset
}

/// 글 칸의 입력 `text`를 어떻게 저장할지. 앞뒤 공백은 뺀다. `current`는 지금 값, `isSet`은 파일에 적혀 있는지
func textCommit(_ text: String, current: String, isSet: Bool) -> TextCommit {
    let t = text.trimmingCharacters(in: .whitespaces)
    if t.isEmpty { return isSet ? .reset : .none }
    return t == current && isSet ? .none : .save(t)
}

/// 숫자 칸에서 읽은 값을 min·max 안으로 맞춘다
/// 숫자 칸의 너비(pt). 최댓값을 세 자리 쉼표로 적은 글이 다 보이게 한다(#1142)
func numberFieldWidth(maxValue: Double?) -> Double {
    guard let m = maxValue, m.isFinite else { return 64 }
    let digits = String(Int(Swift.min(abs(m), 1e15).rounded())).count
    let chars = digits + (digits - 1) / 3 // 쉼표
    return Swift.max(64, Double(chars) * 9 + 18)
}

func clampNumber(_ d: Double, min lo: Double?, max hi: Double?) -> Double {
    var v = d
    if let lo, v < lo { v = lo }
    if let hi, v > hi { v = hi }
    return v
}

/// `#rrggbb` → (r, g, b) 0...1. 비었거나 모양이 틀리면 nil
func parseHexColor(_ s: String) -> (Double, Double, Double)? {
    var t = s.trimmingCharacters(in: .whitespaces)
    if t.hasPrefix("#") { t.removeFirst() }
    guard t.count == 6, let n = UInt32(t, radix: 16) else { return nil }
    return (Double((n >> 16) & 0xff) / 255, Double((n >> 8) & 0xff) / 255, Double(n & 0xff) / 255)
}

/// 0...1 값 셋 → `#rrggbb`
func formatHexColor(_ r: Double, _ g: Double, _ b: Double) -> String {
    func byte(_ x: Double) -> Int { Int((Swift.min(Swift.max(x, 0), 1) * 255).rounded()) }
    return String(format: "#%02x%02x%02x", byte(r), byte(g), byte(b))
}

// MARK: 한글 글꼴(#1113)

/// 한글 글꼴 항목의 키. 설정 파일에서는 한글 범위 `font-codepoint-map` 한 줄이 이 값을 들고 있다
let hangulFontKey = "font-codepoint-map"

/// 미리보기·실제 렌더러가 한글 자모·호환 자모·확장 A·음절·확장 B에 쓰는 범위(`+set-config`가 적는 줄과 같다)
func isHangulScalar(_ u: Unicode.Scalar) -> Bool {
    switch u.value {
    case 0x1100...0x11FF, 0x3130...0x318F, 0xA960...0xA97F, 0xAC00...0xD7FF: return true
    default: return false
    }
}

/// 글을 한글 조각과 나머지 조각으로 가른다(차례 그대로, 이어 붙이면 원래 글). 미리보기가 조각마다 글꼴을 달리 쓴다
func splitHangulRuns(_ text: String) -> [(text: String, hangul: Bool)] {
    var out: [(text: String, hangul: Bool)] = []
    for u in text.unicodeScalars {
        let h = isHangulScalar(u)
        if let last = out.last, last.hangul == h {
            out[out.count - 1].text.unicodeScalars.append(u)
        } else {
            out.append((String(u), h))
        }
    }
    return out
}

/// 고른 한글 글꼴 이름. 비었으면 "자동": Pretendard가 깔려 있으면 Pretendard, 없으면 Apple SD Gothic Neo
func resolveHangulFamily(_ value: String, installed: (String) -> Bool) -> String {
    if !value.isEmpty { return value }
    return installed("Pretendard") ? "Pretendard" : "Apple SD Gothic Neo"
}
