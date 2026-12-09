// 설정 창 화면(#1106): 왼쪽 목록(색 아이콘 + 검색), 오른쪽 위 미리보기 카드, 모양 그룹의 테마 카드 격자.
// 모든 조작은 저장을 기다리지 않고 바로 화면 값에 들어가고(Store), 미리보기는 끄는 중인 값까지 따라간다
import SwiftUI

// MARK: 바깥 틀

struct SettingsView: View {
    @ObservedObject var store: SettingsStore
    @State private var selection: String?
    @State private var query: String
    /// 그림 찍기용: 창 서버 없이 그리면 NavigationSplitView의 왼쪽 목록이 비므로 같은 내용을 HStack으로 놓는다
    private let flatLayout: Bool

    init(store: SettingsStore, selection: String? = nil, query: String = "", flatLayout: Bool = false) {
        self.store = store
        self.flatLayout = flatLayout
        _selection = State(initialValue: selection)
        _query = State(initialValue: query)
    }

    private var searching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        SwiftUI.Group {
            if let schema = store.schema {
                if flatLayout {
                    HStack(spacing: 0) {
                        Sidebar(groups: schema.groups, selection: $selection, store: store).frame(width: 210)
                        Divider()
                        DetailPane(schema: schema, selection: selection ?? schema.groups.first?.id, query: query, store: store)
                    }
                    .background(Color(nsColor: .windowBackgroundColor))
                } else {
                    NavigationSplitView {
                        Sidebar(groups: schema.groups, selection: $selection, store: store)
                            .navigationSplitViewColumnWidth(min: 190, ideal: 210, max: 250)
                    } detail: {
                        DetailPane(schema: schema, selection: selection ?? schema.groups.first?.id, query: query, store: store)
                    }
                    .searchable(text: $query, placement: .sidebar, prompt: "설정 검색")
                }
            } else {
                VStack {
                    Spacer()
                    if let e = store.error {
                        ErrorBanner(message: e) { store.error = nil }.padding(16)
                    } else {
                        ProgressView()
                    }
                    Spacer()
                }
                .frame(maxWidth: .infinity)
            }
        }
        .frame(minWidth: 820, idealWidth: 900, minHeight: 560, idealHeight: 660)
        .onAppear { store.load() }
    }
}

/// 그룹마다 다른 색(macOS 시스템 설정처럼)
func groupColor(_ id: String) -> Color {
    switch id {
    case "font": return .blue
    case "appearance": return .pink
    case "cursor": return .orange
    case "window": return .teal
    case "shell": return .purple
    case "input": return .gray
    case "notify": return .red
    case "quick": return .mint
    case "update": return .green
    default: return .indigo
    }
}

struct Sidebar: View {
    let groups: [Group]
    @Binding var selection: String?
    let store: SettingsStore

    var body: some View {
        List(selection: $selection) {
            ForEach(groups) { g in
                HStack(spacing: 10) {
                    Image(systemName: g.symbol)
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(.white)
                        .frame(width: 26, height: 26)
                        .background(RoundedRectangle(cornerRadius: 6.5, style: .continuous).fill(groupColor(g.id).gradient))
                        .accessibilityHidden(true)
                    Text(g.title)
                }
                .padding(.vertical, 2)
                .tag(g.id)
                .accessibilityElement(children: .combine)
                .accessibilityLabel("\(g.title) 설정")
            }
        }
        .safeAreaInset(edge: .bottom) {
            Button { store.openConfigFile() } label: {
                Label("설정 파일 열기", systemImage: "doc.text")
                    .frame(maxWidth: .infinity)
            }
            .controlSize(.large)
            .padding(12)
            .accessibilityLabel("설정 파일을 편집기로 열기")
        }
    }
}

struct DetailPane: View {
    let schema: Schema
    let selection: String?
    let query: String
    @ObservedObject var store: SettingsStore

    private var group: Group? { schema.groups.first { $0.id == selection } }
    private var q: String { query.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        VStack(spacing: 0) {
            if !q.isEmpty {
                searchResults
            } else if let group {
                if ["font", "appearance", "cursor"].contains(group.id) {
                    PreviewCard(store: store)
                        .padding(.horizontal, 20)
                        .padding(.top, 16)
                        .padding(.bottom, 4)
                }
                ScrollView {
                    ItemCard(items: group.items, store: store)
                        .padding(20)
                }
            }
        }
        .navigationTitle(q.isEmpty ? (group?.title ?? "설정") : "검색 결과")
        .frame(minWidth: 560)
        .overlay(alignment: .bottom) {
            if let e = store.error {
                ErrorBanner(message: e) { store.error = nil }
                    .padding(16)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.easeOut(duration: 0.2), value: store.error)
    }

    private var matches: [(Group, [Item])] {
        schema.groups.compactMap { g in
            let hit = g.items.filter { $0.title.localizedCaseInsensitiveContains(q) || $0.help.localizedCaseInsensitiveContains(q) }
            return hit.isEmpty ? nil : (g, hit)
        }
    }

    @ViewBuilder private var searchResults: some View {
        let found = matches
        if found.isEmpty {
            ContentUnavailableView.search(text: q)
        } else {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    ForEach(found, id: \.0.id) { g, items in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(g.title).font(.headline).foregroundStyle(.secondary).padding(.leading, 4)
                            ItemCard(items: items, store: store)
                        }
                    }
                }
                .padding(20)
            }
        }
    }
}

/// 둥근 사각형 안에 행을 세로로 쌓는다
struct ItemCard: View {
    let items: [Item]
    @ObservedObject var store: SettingsStore

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.element.key) { i, item in
                if i > 0 { Divider().padding(.leading, 16) }
                ItemRow(item: item, store: store).id("\(item.key)#\(store.revision)")
            }
        }
        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(Color(nsColor: .controlBackgroundColor)))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color(nsColor: .separatorColor).opacity(0.6)))
    }
}

struct ErrorBanner: View {
    let message: String
    let dismiss: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.red).font(.title3)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text("저장하지 못했습니다").font(.headline)
                Text(message).font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 8)
            Button(action: dismiss) { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                .buttonStyle(.plain)
                .help("알림 닫기")
                .accessibilityLabel("알림 닫기")
        }
        .padding(12)
        .frame(maxWidth: 560)
        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(.regularMaterial))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.red.opacity(0.45)))
        .shadow(color: .black.opacity(0.18), radius: 10, y: 3)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("오류: \(message)")
    }
}

// MARK: 행과 조작

struct ItemRow: View {
    let item: Item
    @ObservedObject var store: SettingsStore

    private var isPair: Bool { item.kind == .number && !item.value.isEmpty && Double(item.value) == nil }

    var body: some View {
        if item.kind == .theme {
            VStack(alignment: .leading, spacing: 10) {
                header
                ThemeSection(item: item, store: store)
            }
            .padding(.horizontal, 16).padding(.vertical, 12)
        } else {
            HStack(alignment: .center, spacing: 12) {
                titleBlock
                Spacer(minLength: 12)
                control
                resetButton
            }
            .padding(.horizontal, 16).padding(.vertical, 11)
        }
    }

    private var titleBlock: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(item.title)
            if !item.help.isEmpty {
                Text(item.help).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
        .layoutPriority(1)
    }

    private var header: some View {
        HStack(alignment: .top) {
            titleBlock
            Spacer()
            resetButton
        }
    }

    /// 값이 설정됐을 때만 보이는 작은 되돌림 단추
    @ViewBuilder private var resetButton: some View {
        if item.set {
            Button { store.reset(item.key) } label: {
                Image(systemName: "arrow.uturn.backward.circle.fill").foregroundStyle(.secondary).imageScale(.large)
            }
            .buttonStyle(.plain)
            .help("이 항목을 설정 파일에서 지우고 기본값으로 돌립니다")
            .accessibilityLabel("\(item.title) 기본값으로 되돌리기")
        } else if item.kind != .theme {
            // 자리를 비워 두어 단추가 생겨도 조작 칸이 밀리지 않게 한다
            Color.clear.frame(width: 20, height: 20)
        }
    }

    @ViewBuilder private var control: some View {
        switch item.kind {
        case .bool: BoolControl(item: item, store: store)
        // window-padding-x의 "2,4" 같은 쌍은 밀대로 못 보이므로 글 칸으로 보인다
        case .number where isPair: StringControl(item: item, store: store)
        case .number: NumberControl(item: item, store: store)
        case .enum: EnumControl(item: item, store: store)
        case .font: SearchControl(item: item, store: store)
        case .theme: EmptyView()
        case .color: ColorControl(item: item, store: store)
        case .string: StringControl(item: item, store: store)
        }
    }
}

struct BoolControl: View {
    let item: Item
    let store: SettingsStore
    @State private var on = false

    var body: some View {
        Toggle(item.title, isOn: $on).labelsHidden()
            .toggleStyle(.switch)
            .accessibilityLabel(item.title)
            .onAppear { on = item.value == "true" }
            .onChange(of: on) { _, new in
                if new != (item.value == "true") { store.save(item.key, new ? "true" : "false") }
            }
    }
}

struct NumberControl: View {
    let item: Item
    let store: SettingsStore
    @State private var draft = 0.0
    @State private var dragging = false
    @State private var ready = false
    @StateObject private var send = ThrottleBox()

    private var lo: Double { item.min ?? 0 }
    private var hi: Double { Swift.max(item.max ?? lo + 100, lo + 1) }
    /// 불투명도처럼 0~1인 값은 %로 보인다
    private var isFraction: Bool { lo >= 0 && hi <= 1 }

    var body: some View {
        HStack(spacing: 10) {
            Slider(value: $draft, in: lo...hi) { editing in
                dragging = editing
                if !editing { send.flush() } // 놓을 때 마지막 값은 반드시 저장
            }
            .frame(width: 170)
            .accessibilityLabel(item.title)
            .accessibilityValue(isFraction ? "\(Int((snap(draft) * 100).rounded()))퍼센트" : formatNumber(snap(draft)))
            if isFraction {
                Text("\(Int((snap(draft) * 100).rounded()))%")
                    .monospacedDigit().foregroundStyle(.secondary)
                    .frame(width: 44, alignment: .trailing)
                    .accessibilityHidden(true)
            } else {
                TextField("", value: $draft, format: .number)
                    .textFieldStyle(.roundedBorder)
                    .multilineTextAlignment(.trailing)
                    .frame(width: numberFieldWidth(maxValue: item.max))
                    .accessibilityLabel("\(item.title) 값")
                    .onSubmit { settle() } // 숫자 칸은 Enter에 저장
            }
        }
        .onAppear {
            draft = Double(item.value) ?? Double(item.defaultValue) ?? lo
            send.make(key: item.key, store: store)
            DispatchQueue.main.async { ready = true } // 처음 값을 넣는 것은 조작이 아니다
        }
        .onChange(of: draft) { _, _ in if ready { tick() } }
    }

    /// 밀대가 움직일 때마다: 미리보기는 바로, 저장은 약 100ms 간격으로
    private func tick() {
        let text = formatNumber(clampNumber(snap(draft), min: item.min, max: item.max))
        store.preview(item.key, text)
        send.throttle?.push(text)
        if !dragging { send.flush() } // 키보드·글 칸으로 바꾼 값은 바로 저장
    }

    /// 칸 간격(step)에 맞춘다. 밀대에 눈금이 생기지 않게 step 인자를 쓰지 않고 여기서 맞춘다
    private func snap(_ v: Double) -> Double {
        guard let st = item.step, st > 0 else { return v }
        return ((v - lo) / st).rounded() * st + lo
    }

    private func settle() {
        let v = clampNumber(draft, min: item.min, max: item.max)
        draft = v
        let text = formatNumber(v)
        store.preview(item.key, text)
        send.throttle?.push(text)
        send.flush()
    }
}

/// 밀대 하나의 간격 보내기(Throttle)를 SwiftUI 상태로 들고 있는 상자
@MainActor final class ThrottleBox: ObservableObject {
    var throttle: Throttle<String>?
    func make(key: String, store: SettingsStore) {
        guard throttle == nil else { return }
        throttle = Throttle(interval: 0.1, scheduler: MainScheduler()) { [weak store] v in store?.save(key, v) }
    }
    func flush() { throttle?.flush() }
}

struct EnumControl: View {
    let item: Item
    let store: SettingsStore
    @State private var pick = ""

    /// 설정 파일에 목록에 없는 값이 적혀 있어도 고른 것으로 보이게 한다
    private var options: [Option] {
        item.options.contains { $0.value == item.value } ? item.options : item.options + [Option(value: item.value, title: "지금 값: \(item.value)")]
    }

    var body: some View {
        Picker(item.title, selection: $pick) {
            ForEach(options, id: \.value) { Text($0.title).tag($0.value) }
        }
        .labelsHidden()
        .fixedSize()
        .accessibilityLabel(item.title)
        .onAppear { pick = item.value }
        .onChange(of: pick) { _, new in if new != item.value { store.save(item.key, new) } }
    }
}

/// 항목이 많은 글꼴: 검색되는 목록을 띄우는 단추
struct SearchControl: View {
    let item: Item
    let store: SettingsStore
    @State private var open = false
    @State private var query = ""

    private var current: String {
        item.options.first { $0.value == item.value }?.title ?? (item.value.isEmpty ? (item.key == hangulFontKey ? "자동" : "기본") : "지금 값: \(item.value)")
    }
    private var shown: [Option] {
        let q = query.trimmingCharacters(in: .whitespaces)
        return q.isEmpty ? item.options : item.options.filter { $0.title.localizedCaseInsensitiveContains(q) || $0.value.localizedCaseInsensitiveContains(q) }
    }

    var body: some View {
        Button { open = true } label: {
            // 설명이 길어도 단추가 좁아져 이름이 잘리지 않게 제 폭을 지킨다(너무 긴 이름만 줄임표)
            HStack(spacing: 4) {
                Text(current).lineLimit(1).truncationMode(.tail).frame(maxWidth: 220, alignment: .trailing)
                Image(systemName: "chevron.up.chevron.down").font(.caption2)
            }
            .fixedSize()
        }
        .accessibilityLabel("\(item.title): \(current)")
        .popover(isPresented: $open, arrowEdge: .bottom) {
            VStack(spacing: 8) {
                TextField("검색", text: $query).textFieldStyle(.roundedBorder)
                List(shown, id: \.value) { o in
                    Button {
                        open = false
                        if o.value != item.value {
                            // 한글 글꼴의 "자동"은 값이 아니라 줄을 지우는 것이다(되돌림 단추도 같이 사라진다)
                            if o.value.isEmpty && item.key == hangulFontKey { store.reset(item.key) } else { store.save(item.key, o.value) }
                        }
                    } label: {
                        HStack {
                            Text(o.title)
                            Spacer()
                            if o.value == item.value { Image(systemName: "checkmark") }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(10)
            .frame(width: 280, height: 320)
        }
    }
}

struct StringControl: View {
    let item: Item
    let store: SettingsStore
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        TextField(item.defaultValue.isEmpty ? "기본값" : item.defaultValue, text: $text)
            .textFieldStyle(.roundedBorder)
            .frame(width: 220)
            .focused($focused)
            .accessibilityLabel(item.title)
            .onAppear { text = item.value }
            .onSubmit { commit() } // Enter에 저장
            .onChange(of: focused) { _, now in if !now { commit() } } // 초점을 잃어도 저장
    }

    /// 빈 글은 기본값으로 되돌리고(되돌림 단추와 같다), 아니면 저장한다
    private func commit() {
        switch textCommit(text, current: item.value, isSet: item.set) {
        case .none: break
        case .save(let t): store.save(item.key, t)
        case .reset:
            text = ""
            store.reset(item.key)
        }
    }
}

struct ColorControl: View {
    let item: Item
    let store: SettingsStore
    @State private var color = Color.gray
    @State private var ready = false
    @StateObject private var wait = DebounceBox()

    var body: some View {
        HStack(spacing: 8) {
            // 비워 둔 색은 "자동"(커서 색이면 글자색)을 따른다
            if item.value.isEmpty { Text("자동").foregroundStyle(.secondary) }
            ColorPicker(item.title, selection: $color, supportsOpacity: false)
                .labelsHidden()
                .accessibilityLabel(item.title)
        }
        .onAppear {
            let (r, g, b) = parseHexColor(item.value) ?? parseHexColor(item.defaultValue) ?? (0.5, 0.5, 0.5)
            color = Color(.sRGB, red: r, green: g, blue: b)
            wait.make(key: item.key, store: store)
            DispatchQueue.main.async { ready = true }
        }
        .onChange(of: color) { _, new in
            guard ready, let hex = hex(new), hex != item.value.lowercased() else { return }
            store.preview(item.key, hex) // 미리보기는 바로
            wait.debounce?.push(hex) // 저장은 고르다 약 150ms 멈추면
        }
        .onDisappear { wait.debounce?.flush() }
    }

    private func hex(_ c: Color) -> String? {
        guard let n = NSColor(c).usingColorSpace(.sRGB) else { return nil }
        return formatHexColor(Double(n.redComponent), Double(n.greenComponent), Double(n.blueComponent))
    }
}

@MainActor final class DebounceBox: ObservableObject {
    var debounce: Debounce<String>?
    func make(key: String, store: SettingsStore) {
        guard debounce == nil else { return }
        debounce = Debounce(delay: 0.15, scheduler: MainScheduler()) { [weak store] v in store?.save(key, v) }
    }
}

// MARK: 색 도우미

extension Color {
    /// `#rrggbb`. 읽지 못하면 nil
    init?(hex: String?) {
        guard let hex, let (r, g, b) = parseHexColor(hex) else { return nil }
        self.init(.sRGB, red: r, green: g, blue: b)
    }
}

extension ThemeColors {
    /// 색 정보가 없을 때 쓰는 기본 꼴
    static let fallback = ThemeColors(
        bg: "#282c34", fg: "#ffffff", cursor: "#ffffff",
        palette: ["#cc6666", "#b5bd68", "#f0c674", "#81a2be", "#b294bb", "#8abeb7"])
}
