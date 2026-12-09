// 미리보기 카드(#1106): 지금 창 안의 조작 값(끄는 중인 값 포함)으로 그린 미니 터미널.
// 깨비를 기다리지 않는다. 테마 색·글꼴·크기·불투명도·커서·여백을 따른다
import AppKit
import SwiftUI

/// 미리보기에 쓰는 값 한 벌. 글 값에서 읽는 일을 화면에서 떼어 둔다
struct PreviewSpec {
    var colors: ThemeColors
    var family: String
    var size: Double
    var opacity: Double
    var cursorStyle: String
    var cursorColor: String?
    var cursorOpacity: Double
    var padX: Double
    var padY: Double

    @MainActor init(store: SettingsStore) {
        let theme = store.effective("theme") ?? ""
        colors = store.schema?.themeColors(named: theme) ?? store.schema?.defaultThemeColors ?? .fallback
        family = store.effective("font-family") ?? ""
        size = Double(store.effective("font-size") ?? "") ?? 13
        opacity = Double(store.effective("background-opacity") ?? "") ?? 1
        cursorStyle = store.effective("cursor-style") ?? "block"
        let cc = store.effective("cursor-color") ?? ""
        cursorColor = cc.isEmpty ? nil : cc
        cursorOpacity = Double(store.effective("cursor-opacity") ?? "") ?? 1
        // "10,8"처럼 쌍이면 첫 값
        func first(_ k: String, _ d: Double) -> Double {
            Double((store.effective(k) ?? "").split(separator: ",").first.map(String.init) ?? "") ?? d
        }
        padX = first("window-padding-x", 10)
        padY = first("window-padding-y", 8)
    }
}

/// 글꼴 집안 이름 → AppKit 글꼴. 못 찾으면(넣어 둔 JetBrains Mono가 이 프로세스에 없는 경우 등) 시스템 고정폭
func previewFont(family: String, size: Double) -> NSFont {
    let name = family.isEmpty ? "JetBrains Mono" : family
    if let f = NSFontManager.shared.font(withFamily: name, traits: [], weight: 5, size: size) { return f }
    return NSFont.monospacedSystemFont(ofSize: size, weight: .regular)
}

struct PreviewCard: View {
    @ObservedObject var store: SettingsStore

    var body: some View {
        let spec = PreviewSpec(store: store)
        let bg = Color(hex: spec.colors.bg) ?? .black
        // 높이는 글 줄 수와 글자 크기가 정한다(배경이 내용 크기를 따르게 background로 깐다)
        TerminalSample(spec: spec)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background {
                ZStack {
                    Checkerboard()
                    bg.opacity(max(spec.opacity, 0))
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.18)))
        .shadow(color: .black.opacity(0.12), radius: 6, y: 2)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("미리보기")
        .accessibilityValue("테마 \((store.effective("theme") ?? "").isEmpty ? "기본" : store.effective("theme") ?? ""), 글꼴 \(spec.family.isEmpty ? "기본" : spec.family) \(formatNumber(spec.size))포인트, 불투명도 \(Int((spec.opacity * 100).rounded()))퍼센트")
    }
}

/// 투명도가 보이게 뒤에 까는 체크무늬
struct Checkerboard: View {
    var body: some View {
        Canvas { ctx, size in
            let s: CGFloat = 10
            for y in 0..<Int(size.height / s) + 1 {
                for x in 0..<Int(size.width / s) + 1 {
                    let dark = (x + y) % 2 == 0
                    ctx.fill(Path(CGRect(x: CGFloat(x) * s, y: CGFloat(y) * s, width: s, height: s)),
                             with: .color(dark ? Color(white: 0.55) : Color(white: 0.85)))
                }
            }
        }
        .accessibilityHidden(true)
    }
}

struct TerminalSample: View {
    let spec: PreviewSpec

    // 미리보기가 창을 밀어내지 않게 글자 크기는 10~17pt로 맞춘다
    private var nsfont: NSFont { previewFont(family: spec.family, size: min(max(spec.size, 10), 17)) }
    private var cellW: CGFloat { ceil(("M" as NSString).size(withAttributes: [.font: nsfont]).width) }
    private var lineH: CGFloat { ceil(nsfont.ascender - nsfont.descender + nsfont.leading) }
    private var fg: Color { Color(hex: spec.colors.fg) ?? .white }
    private func p(_ i: Int) -> Color { Color(hex: i < spec.colors.palette.count ? spec.colors.palette[i] : nil) ?? fg }
    private var red: Color { p(0) }
    private var green: Color { p(1) }
    private var yellow: Color { p(2) }
    private var blue: Color { p(3) }
    private var magenta: Color { p(4) }
    private var cyan: Color { p(5) }
    private var curColor: Color { Color(hex: spec.cursorColor) ?? Color(hex: spec.colors.cursor) ?? fg }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                ForEach([Color(red: 1, green: 0.37, blue: 0.34), Color(red: 1, green: 0.74, blue: 0.18), Color(red: 0.16, green: 0.79, blue: 0.25)], id: \.self) {
                    Circle().fill($0).frame(width: 9, height: 9)
                }
            }
            .padding(.bottom, 8)
            line([("~ ", blue), ("❯ ", green), ("ls", fg)])
            line([("src ", blue), ("docs ", blue), ("build.sh ", green), ("README.md ", fg), ("logo.png", magenta)])
            line([("~ ", blue), ("❯ ", green), ("echo ", fg), ("\"안녕하세요 깨비\"", yellow)])
            line([("안녕하세요 깨비", fg)])
            HStack(spacing: 0) {
                text([("~ ", blue), ("❯ ", green), ("git status ", fg), ("# ", cyan), ("error", red)])
            }
            HStack(spacing: 0) {
                text([("~ ", blue), ("❯ ", green)])
                cursor(cellW: cellW, lineH: lineH, color: curColor)
            }
        }
        .font(Font(nsfont))
        .lineLimit(1)
        .fixedSize()
        .padding(.horizontal, min(max(spec.padX, 4), 28) + 4)
        .padding(.vertical, min(max(spec.padY, 4), 20) + 4)
        .accessibilityHidden(true)
    }

    private func text(_ parts: [(String, Color)]) -> Text {
        parts.reduce(Text("")) { acc, part in acc + Text(part.0).foregroundColor(part.1) }
    }

    private func line(_ parts: [(String, Color)]) -> some View { text(parts) }

    /// 커서 모양대로 한 칸 크기의 도형을 그린다
    @ViewBuilder private func cursor(cellW: CGFloat, lineH: CGFloat, color: Color) -> some View {
        let o = spec.cursorOpacity
        switch spec.cursorStyle {
        case "bar": Rectangle().fill(color.opacity(o)).frame(width: max(2, cellW * 0.15), height: lineH)
        case "underline":
            Rectangle().fill(color.opacity(o)).frame(width: cellW, height: max(2, lineH * 0.12))
                .frame(width: cellW, height: lineH, alignment: .bottom)
        case "block_hollow": Rectangle().strokeBorder(color.opacity(o), lineWidth: 1.5).frame(width: cellW, height: lineH)
        default: Rectangle().fill(color.opacity(o)).frame(width: cellW, height: lineH)
        }
    }
}
