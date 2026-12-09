// 짝 테마 `theme = light:A,dark:B`(Ghostty 1.4 문법, #1141)를 다루는 순수 함수. Foundation만 쓴다: 시험 실행 파일도 이 파일을 그대로 빌드한다.
// 깨비 config.rs의 is_split_theme·pick_theme_name과 같은 규칙이다: 쉼표로 나누고 `light:`·`dark:` 앞붙이만 본다.
// 테마 이름 안의 콜론(`Analog Heartbeat: Phosphor`)은 앞붙이 뒤에 있으므로 건드리지 않는다
import Foundation

enum ThemeSide { case light, dark }

enum ThemePair {
    private static func parts(_ v: String) -> (light: String?, dark: String?) {
        var light: String?, dark: String?
        for raw in v.split(separator: ",", omittingEmptySubsequences: false) {
            let part = raw.trimmingCharacters(in: .whitespaces)
            if part.hasPrefix("light:") {
                light = String(part.dropFirst("light:".count)).trimmingCharacters(in: .whitespaces)
            } else if part.hasPrefix("dark:") {
                dark = String(part.dropFirst("dark:".count)).trimmingCharacters(in: .whitespaces)
            }
        }
        return (light, dark)
    }

    /// `light:`와 `dark:`가 둘 다 있는 값인가(한쪽만 있으면 깨비는 그 이름을 두 모양에 다 쓴다)
    static func isSplit(_ v: String) -> Bool {
        let p = parts(v)
        return p.light != nil && p.dark != nil
    }

    /// 그 모양(`dark`)에서 깨비가 고르는 테마 이름. 짝이 아니면 값 그대로(깨비 `pick_theme_name`과 같다)
    static func name(_ v: String, dark: Bool) -> String {
        let p = parts(v)
        if p.light == nil && p.dark == nil { return v.trimmingCharacters(in: .whitespaces) }
        let pick = dark ? (p.dark ?? p.light) : (p.light ?? p.dark)
        return pick ?? ""
    }

    static func value(light: String, dark: String) -> String { "light:\(light),dark:\(dark)" }

    /// 켤 때: 지금 테마를 양쪽에 채운다. 테마를 안 골랐으면(빈 값) 쓸 것이 없어 nil(고를 때까지 파일은 그대로)
    static func expand(_ v: String, systemDark: Bool) -> String? {
        let n = name(v, dark: systemDark)
        return n.isEmpty ? nil : value(light: n, dark: n)
    }

    /// 끌 때: 지금 시스템 모양 쪽 테마 하나만 남긴다. 비었으면 빈 값(기본 테마)
    static func collapse(_ v: String, systemDark: Bool) -> String { name(v, dark: systemDark) }

    /// 한쪽을 고를 때의 새 값. 다른 쪽은 지금 그 쪽 값을 두되, 비어 있으면(짝이 아니고 테마를 안 골랐을 때) 고른 이름으로 채운다
    static func choose(_ v: String, side: ThemeSide, name picked: String) -> String {
        let light = name(v, dark: false)
        let dark = name(v, dark: true)
        switch side {
        case .light: return value(light: picked, dark: dark.isEmpty ? picked : dark)
        case .dark: return value(light: light.isEmpty ? picked : light, dark: picked)
        }
    }
}
