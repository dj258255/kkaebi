// 저장을 한 줄로 세우고, 밀대처럼 잦은 값은 간격을 두어 보내는 순수 타입들(#1106).
// 화면·프로세스를 모른다. 시계와 저장기를 밖에서 넣어 주므로 시험이 가짜로 갈아 끼운다.
// 모두 한 스레드(메인)에서만 쓴다.
import Foundation

/// 한 번 저장이 끝났을 때 알리는 결과
struct SaveOutcome: Equatable {
    var key: String
    /// 저장하려던 값(nil이면 기본값으로 되돌림)
    var value: String?
    var error: SettingsError?
    /// 이 저장이 끝나고 기다리는 저장이 없는가
    var idle: Bool
}

/// 저장을 한 줄로 세운다: 동시에 하나만 돌고, 도는 동안 같은 키의 새 값이 오면 마지막 값만 남긴다.
/// 늦게 끝난 옛 저장이 새 값을 덮을 수 없다(다음 저장은 앞 저장이 끝난 뒤에야 시작하므로)
final class SaveQueue {
    typealias Saver = (_ key: String, _ value: String?, _ done: @escaping (SettingsError?) -> Void) -> Void

    private let saver: Saver
    private let onFinish: (SaveOutcome) -> Void
    private var running = false
    /// 기다리는 값. 키마다 하나이고 `order`가 기다린 차례다
    private var pending: [String: String?] = [:]
    private var order: [String] = []

    init(saver: @escaping Saver, onFinish: @escaping (SaveOutcome) -> Void) {
        self.saver = saver
        self.onFinish = onFinish
    }

    var isIdle: Bool { !running && pending.isEmpty }

    func enqueue(_ key: String, _ value: String?) {
        if running {
            if pending[key] == nil { order.append(key) }
            pending[key] = .some(value)
        } else {
            start(key, value)
        }
    }

    private func start(_ key: String, _ value: String?) {
        running = true
        saver(key, value) { [self] error in
            running = false
            var next: (String, String?)?
            if !order.isEmpty {
                let k = order.removeFirst()
                next = (k, pending.removeValue(forKey: k) ?? nil)
            }
            onFinish(SaveOutcome(key: key, value: value, error: error, idle: next == nil))
            if let (k, v) = next { start(k, v) }
        }
    }
}

/// 몇 초 뒤에 한 번 부르는 시계. 시험은 가짜로 바꾼다
protocol Scheduler: AnyObject {
    var now: Double { get }
    /// `delay`초 뒤에 `block`을 부른다. 돌려주는 함수를 부르면 취소한다
    func after(_ delay: Double, _ block: @escaping () -> Void) -> () -> Void
}

/// 진짜 시계(메인 큐)
final class MainScheduler: Scheduler {
    var now: Double { ProcessInfo.processInfo.systemUptime }
    func after(_ delay: Double, _ block: @escaping () -> Void) -> () -> Void {
        let item = DispatchWorkItem(block: block)
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: item)
        return { item.cancel() }
    }
}

/// 앞쪽 즉시 + 간격(throttle): 첫 값은 바로 내보내고, 그 뒤 값은 `interval`마다 마지막 것 하나만 내보낸다.
/// `flush`(밀대를 놓을 때)는 기다리는 마지막 값을 바로 내보낸다. 방금 내보낸 값과 같은 값은 다시 내보내지 않는다
final class Throttle<V: Equatable> {
    private let interval: Double
    private let scheduler: Scheduler
    private let emit: (V) -> Void
    private var lastEmit: Double?
    private var lastValue: V?
    private var latest: V?
    private var cancel: (() -> Void)?

    init(interval: Double, scheduler: Scheduler, emit: @escaping (V) -> Void) {
        self.interval = interval
        self.scheduler = scheduler
        self.emit = emit
    }

    func push(_ v: V) {
        latest = v
        if cancel != nil { return } // 기다리는 시계가 있으면 거기서 마지막 값이 나간다
        let wait = lastEmit.map { interval - (scheduler.now - $0) } ?? 0
        if wait <= 0 {
            send()
        } else {
            cancel = scheduler.after(wait) { [weak self] in
                self?.cancel = nil
                self?.send()
            }
        }
    }

    func flush() {
        cancel?()
        cancel = nil
        send()
    }

    private func send() {
        guard let v = latest else { return }
        latest = nil
        if v == lastValue { return }
        lastValue = v
        lastEmit = scheduler.now
        emit(v)
    }
}

/// 멈춤(debounce): 마지막 값이 오고 `delay`초 동안 새 값이 없으면 그 값을 내보낸다(색 고르기)
final class Debounce<V> {
    private let delay: Double
    private let scheduler: Scheduler
    private let emit: (V) -> Void
    private var latest: V?
    private var cancel: (() -> Void)?

    init(delay: Double, scheduler: Scheduler, emit: @escaping (V) -> Void) {
        self.delay = delay
        self.scheduler = scheduler
        self.emit = emit
    }

    func push(_ v: V) {
        latest = v
        cancel?()
        cancel = scheduler.after(delay) { [weak self] in
            self?.cancel = nil
            self?.fire()
        }
    }

    func flush() {
        cancel?()
        cancel = nil
        fire()
    }

    private func fire() {
        guard let v = latest else { return }
        latest = nil
        emit(v)
    }
}
