// 테마 카드 격자(#1106): 바탕색 위 "Aa"와 팔레트 점, 이름. 검색·전체/어두움/밝음 거르기, 고른 카드는 강조색 테두리.
// 914개라 LazyVGrid로 그리고, 카드를 누르거나 목록에 초점이 있을 때 화살표 키로 옮기면 바로 적용한다
import SwiftUI

enum ThemeFilter: String, CaseIterable, Identifiable {
    case all = "전체", dark = "어두움", light = "밝음"
    var id: String { rawValue }
}

/// 거르기·검색을 적용한 카드 목록. 화면과 떼어 둔 순수 함수
func filterThemes(_ options: [Option], defaultColors: ThemeColors?, query: String, filter: ThemeFilter) -> [Option] {
    let q = query.trimmingCharacters(in: .whitespaces)
    return options.filter { o in
        if !q.isEmpty, !(o.title.localizedCaseInsensitiveContains(q) || o.value.localizedCaseInsensitiveContains(q)) { return false }
        switch filter {
        case .all: return true
        case .dark: return (o.colors ?? (o.value.isEmpty ? defaultColors : nil))?.isDark ?? false
        case .light: return !((o.colors ?? (o.value.isEmpty ? defaultColors : nil))?.isDark ?? true)
        }
    }
}

/// 테마 항목 한 칸(#1141): "시스템 모양 따라 바꾸기" 켜기 단추와 카드 목록. 켜면 "밝을 때"·"어두울 때" 목록 둘이 되고
/// 고르면 `theme = light:A,dark:B`로 적는다(쓰는 법은 `ThemePair`)
struct ThemeSection: View {
    let item: Item
    @ObservedObject var store: SettingsStore
    @Environment(\.colorScheme) private var colorScheme
    @State private var splitOn: Bool

    init(item: Item, store: SettingsStore) {
        self.item = item
        self.store = store
        _splitOn = State(initialValue: ThemePair.isSplit(item.value))
    }

    private var systemDark: Bool { colorScheme == .dark }

    var body: some View {
        let defaults = store.schema?.defaultThemeColors
        VStack(alignment: .leading, spacing: 10) {
            Toggle(isOn: Binding(get: { splitOn }, set: setSplit)) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("시스템 모양 따라 바꾸기")
                    Text("시스템이 밝을 때와 어두울 때 다른 테마를 씁니다").font(.caption).foregroundStyle(.secondary)
                }
            }
            .toggleStyle(.switch)
            .accessibilityLabel("시스템 모양 따라 바꾸기")
            if splitOn {
                ThemeGallery(title: "밝을 때", options: item.options.filter { !$0.value.isEmpty }, defaultColors: defaults,
                             selected: ThemePair.name(item.value, dark: false)) { pick(.light, $0) }
                ThemeGallery(title: "어두울 때", options: item.options.filter { !$0.value.isEmpty }, defaultColors: defaults,
                             selected: ThemePair.name(item.value, dark: true)) { pick(.dark, $0) }
            } else {
                ThemeGallery(title: nil, options: item.options, defaultColors: defaults,
                             selected: ThemePair.name(item.value, dark: systemDark)) { save($0) }
            }
        }
        .onChange(of: item.value) { _, v in
            if ThemePair.isSplit(v) { splitOn = true } else if !item.set { splitOn = false }
        }
    }

    private func save(_ v: String) {
        if v == item.value { return }
        store.save(item.key, v.isEmpty ? nil : v)
    }

    private func pick(_ side: ThemeSide, _ name: String) {
        save(ThemePair.choose(item.value, side: side, name: name))
    }

    /// 켜면 지금 테마를 양쪽에 채우고(테마를 안 골랐으면 고를 때까지 파일은 그대로), 끄면 지금 시스템 모양 쪽 하나만 남긴다
    private func setSplit(_ on: Bool) {
        splitOn = on
        if on {
            if let v = ThemePair.expand(item.value, systemDark: systemDark) { save(v) }
        } else {
            save(ThemePair.collapse(item.value, systemDark: systemDark))
        }
    }
}

struct ThemeGallery: View {
    /// 짝 테마의 쪽 이름("밝을 때"·"어두울 때"). 하나만 고를 때는 nil
    let title: String?
    let options: [Option]
    let defaultColors: ThemeColors?
    let selected: String
    let onChoose: (String) -> Void
    @State private var query = ""
    @State private var filter = ThemeFilter.all
    @FocusState private var focused: Bool

    private static let cardMin: CGFloat = 132
    private static let gap: CGFloat = 10

    private var prefix: String { title.map { "\($0) " } ?? "" }

    private var shown: [Option] {
        filterThemes(options, defaultColors: defaultColors, query: query, filter: filter)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title { Text(title).font(.subheadline.weight(.semibold)) }
            HStack(spacing: 10) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
                    TextField("테마 검색", text: $query).textFieldStyle(.plain).accessibilityLabel("\(prefix)테마 검색")
                    if !query.isEmpty {
                        Button { query = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                            .buttonStyle(.plain).accessibilityLabel("검색어 지우기")
                    }
                }
                .padding(.horizontal, 8).padding(.vertical, 5)
                .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(Color(nsColor: .textBackgroundColor)))
                .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(Color(nsColor: .separatorColor)))
                Picker("밝기", selection: $filter) {
                    ForEach(ThemeFilter.allCases) { Text($0.rawValue).tag($0) }
                }
                .pickerStyle(.segmented).labelsHidden().frame(width: 190)
                .accessibilityLabel("\(prefix)테마 밝기 거르기")
                Text("\(shown.count)개").font(.caption).foregroundStyle(.secondary).monospacedDigit()
                    .frame(minWidth: 44, alignment: .trailing)
            }
            grid
        }
    }

    private var grid: some View {
        GeometryReader { geo in
            let cols = Self.columns(for: geo.size.width - 20)
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Self.gap), count: cols), spacing: Self.gap) {
                        ForEach(shown, id: \.value) { o in
                            ThemeCard(option: o, defaultColors: defaultColors, selected: o.value == selected)
                                .id(o.value)
                                .onTapGesture {
                                    focused = true
                                    choose(o.value)
                                }
                        }
                    }
                    .padding(10)
                }
                .onAppear { proxy.scrollTo(selected, anchor: .center) }
                .onChange(of: selected) { _, v in withAnimation(.easeOut(duration: 0.15)) { proxy.scrollTo(v) } }
                .focusable()
                .focused($focused)
                .onKeyPress(phases: [.down, .repeat]) { press in move(press.key, cols: cols) }
            }
            .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Color.primary.opacity(0.045)))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(focused ? Color.accentColor : Color(nsColor: .separatorColor), lineWidth: focused ? 2 : 1))
        }
        .frame(height: 280)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(prefix)테마 목록")
    }

    static func columns(for width: CGFloat) -> Int { max(2, Int((width + gap) / (cardMin + gap))) }

    private func choose(_ v: String) { if v != selected { onChoose(v) } }

    /// 화살표 키로 옮기면 바로 적용한다
    private func move(_ key: KeyEquivalent, cols: Int) -> KeyPress.Result {
        let list = shown
        guard !list.isEmpty else { return .ignored }
        let delta: Int
        switch key {
        case .leftArrow: delta = -1
        case .rightArrow: delta = 1
        case .upArrow: delta = -cols
        case .downArrow: delta = cols
        default: return .ignored
        }
        let cur = list.firstIndex { $0.value == selected }
        let next = cur.map { min(max($0 + delta, 0), list.count - 1) } ?? 0
        choose(list[next].value)
        return .handled
    }
}

struct ThemeCard: View {
    let option: Option
    let defaultColors: ThemeColors?
    let selected: Bool

    var body: some View {
        let c = option.colors ?? (option.value.isEmpty ? defaultColors : nil) ?? .fallback
        let bg = Color(hex: c.bg) ?? .black
        let fg = Color(hex: c.fg) ?? .white
        VStack(spacing: 5) {
            ZStack(alignment: .bottomLeading) {
                RoundedRectangle(cornerRadius: 8, style: .continuous).fill(bg)
                VStack(alignment: .leading, spacing: 8) {
                    Text("Aa").font(.system(size: 20, weight: .semibold, design: .rounded)).foregroundStyle(fg)
                    HStack(spacing: 4) {
                        ForEach(Array(c.palette.prefix(6).enumerated()), id: \.offset) { _, hex in
                            Circle().fill(Color(hex: hex) ?? fg).frame(width: 10, height: 10)
                        }
                    }
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(height: 66)
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Color.primary.opacity(0.15)))
            Text(option.title).font(.caption).lineLimit(1).truncationMode(.tail)
                .foregroundStyle(selected ? Color.accentColor : .primary)
                .frame(maxWidth: .infinity)
        }
        .padding(5)
        .overlay(RoundedRectangle(cornerRadius: 11, style: .continuous).strokeBorder(Color.accentColor, lineWidth: selected ? 3 : 0))
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(option.title) 테마")
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}
