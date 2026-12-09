import Mosaic
import UIKit

@MainActor
final class Measure {
    private let map: MapView
    private let resources: URL
    private let only: Set<String>
    private let file: URL
    private var lines: [String] = []
    private var reports = 0
    private var current = ""
    private var task: Task<Void, Never>?

    init(map: MapView, resources: URL, only: String) {
        self.map = map
        self.resources = resources
        self.only = Set(only.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) })
        file = URL.documentsDirectory.appendingPathComponent("measure.txt")
        map.interactive = false
        map.languages = Locale.preferredLanguages
        map.look = resources.appendingPathComponent("look", isDirectory: true)
        map.onReport = { [weak self] kind, message in
            guard let self else { return }
            reports += 1
            write("report \(current) kind=\(kind) \(message)")
        }
    }

    func start() {
        guard task == nil else { return }
        UIApplication.shared.isIdleTimerDisabled = true
        task = Task { await all() }
    }

    private func all() async {
        let missing = Clock.shared.install()
        let screen = map.window?.windowScene?.screen
        let hz = Double(screen?.maximumFramesPerSecond ?? 60)
        let scale = map.contentScaleFactor
        write(
            "device \(machine()) ios=\(UIDevice.current.systemVersion) px=\(Int(map.bounds.width * scale))x"
                + "\(Int(map.bounds.height * scale)) hz=\(Int(hz)) thermal=\(thermal()) "
                + "low_power=\(ProcessInfo.processInfo.isLowPowerModeEnabled) unwrapped=\(missing.joined(separator: ","))")
        for run in runs where selected(run) {
            current = "view=\(run.view.key) archive=\(run.archive) light=\(run.light == 1 ? "day" : "night")"
            let url = resources.appendingPathComponent(run.archive)
            guard FileManager.default.fileExists(atPath: url.path) else {
                write("\(current) skipped: the archive is not bundled")
                continue
            }
            if map.tiles != url { map.tiles = url }
            map.light = run.light
            map.camera = run.view.camera
            reports = 0
            let loaded = await settle()
            Clock.shared.start()
            await Turner.turn(map, from: run.view.camera, seconds: turnSeconds)
            Clock.shared.pause()
            try? await Task.sleep(for: .milliseconds(300))
            write(summary(Clock.shared.collect(), hz: hz, loaded: loaded))
        }
        write("done thermal=\(thermal())")
        UIApplication.shared.isIdleTimerDisabled = false
        exit(0)
    }

    private func selected(_ run: Run) -> Bool {
        only.contains("all") || only.contains(run.view.key)
            || only.contains("\(run.view.key)@\(run.archive.replacingOccurrences(of: ".pmtiles", with: ""))")
    }

    private func settle() async -> (seconds: Double, quiet: Bool) {
        let begin = CACurrentMediaTime()
        while true {
            try? await Task.sleep(for: .milliseconds(250))
            let now = CACurrentMediaTime()
            let last = max(Clock.shared.lastTick, begin)
            if now - last >= quietSeconds { return (last - begin, true) }
            if now - begin >= settleLimit { return (now - begin, false) }
        }
    }

    private func summary(_ s: Sample, hz: Double, loaded: (seconds: Double, quiet: Bool)) -> String {
        let shown = s.presents.sorted()
        let intervals = zip(shown.dropFirst(), shown).map { $0 - $1 }.sorted()
        let refresh = 1 / hz
        let fps = shown.count > 1 ? Double(shown.count - 1) / (shown.last! - shown.first!) : 0
        let calls = s.calls.sorted()
        let waits = s.waits.sorted()
        let link = s.linkIntervals.sorted()
        let gpu = s.gpuFrames.values.sorted()
        let busy = (gpu.reduce(0, +) + s.gpuOutside) / max(s.ended - s.began, 0.001)
        return [
            current, "hz=\(Int(hz))", "link_hz=\(f(link.isEmpty ? 0 : 1 / percentile(link, 0.5), 0))",
            "ticks=\(calls.count)", "frames=\(shown.count)", "unpresented=\(s.unpresented)", "fps=\(f(fps, 1))",
            "interval_ms=p50:\(ms(intervals, 0.5)),p95:\(ms(intervals, 0.95)),p99:\(ms(intervals, 0.99))",
            "late1=\(intervals.filter { $0 > 1.25 * refresh }.count)",
            "late2=\(intervals.filter { $0 > 2.25 * refresh }.count)",
            "call_ms=p50:\(ms(calls, 0.5)),p95:\(ms(calls, 0.95)),max:\(ms(calls, 1))",
            "drawable_wait_ms=p50:\(ms(waits, 0.5)),p95:\(ms(waits, 0.95))",
            "gpu_ms=p50:\(ms(gpu, 0.5)),p95:\(ms(gpu, 0.95)),max:\(ms(gpu, 1))", "gpu_busy=\(f(busy * 100, 0))%",
            "loaded_s=\(f(loaded.seconds, 1))\(loaded.quiet ? "" : "(still drawing)")", "thermal=\(thermal())",
            "reports=\(reports)",
        ].joined(separator: " ")
    }

    private func write(_ text: String) {
        let line = "measure: \(text)"
        print(line)
        fflush(stdout)
        lines.append(line)
        try? (lines.joined(separator: "\n") + "\n").write(to: file, atomically: true, encoding: .utf8)
    }

    private func thermal() -> String {
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: "nominal"
        case .fair: "fair"
        case .serious: "serious"
        case .critical: "critical"
        @unknown default: "unknown"
        }
    }

    private func machine() -> String {
        var info = utsname()
        uname(&info)
        return withUnsafeBytes(of: &info.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }
}

private let turnSeconds = 10.0
private let degreesPerSecond = 6.0
private let quietSeconds = 2.0
private let settleLimit = 30.0

private struct View {
    let key: String
    let camera: Camera
}

private struct Run {
    let view: View
    let archive: String
    let light: Double
}

private let street = View(key: "street", camera: Camera(lon: 12.4605, lat: 41.9075, zoom: 17.6, bearing: 0, tilt: 60))
private let colosseum = View(
    key: "colosseum", camera: Camera(lon: 12.4924, lat: 41.8898, zoom: 17.2, bearing: 15, tilt: 58))
private let city = View(key: "city", camera: Camera(lon: 12.4790, lat: 41.8930, zoom: 15, bearing: 320, tilt: 60))
private let trees = View(key: "trees", camera: Camera(lon: 12.4912, lat: 41.8806, zoom: 16.5, bearing: 20, tilt: 55))
private let globe = View(key: "globe", camera: Camera(lon: 12, lat: 48, zoom: 2.5, bearing: 0, tilt: 0))

private let runs: [Run] = [
    ("rome.pmtiles", [street, colosseum, city, trees]),
    ("rome_boreal.pmtiles", [city, trees]),
    ("world.pmtiles", [globe]),
].flatMap { archive, views in
    views.flatMap { view in [1.0, 0.0].map { Run(view: view, archive: archive, light: $0) } }
}

private func percentile(_ sorted: [Double], _ q: Double) -> Double {
    sorted.isEmpty ? 0 : sorted[min(sorted.count - 1, Int((Double(sorted.count - 1) * q).rounded()))]
}

private func ms(_ sorted: [Double], _ q: Double) -> String {
    f(percentile(sorted, q) * 1000, 2)
}

private func f(_ value: Double, _ digits: Int) -> String {
    String(format: "%.\(digits)f", value)
}

@MainActor
private final class Turner: NSObject {
    private let step: (Double) -> Bool
    private let finished: () -> Void
    private var began: Double?

    private init(step: @escaping (Double) -> Bool, finished: @escaping () -> Void) {
        self.step = step
        self.finished = finished
    }

    static func turn(_ map: MapView, from camera: Camera, seconds: Double) async {
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            let turner = Turner(
                step: { elapsed in
                    var next = camera
                    next.bearing = camera.bearing + degreesPerSecond * elapsed
                    map.camera = next
                    return elapsed < seconds
                },
                finished: { done.resume() })
            let link = CADisplayLink(target: turner, selector: #selector(tick(_:)))
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
            link.add(to: .main, forMode: .common)
        }
    }

    @objc private func tick(_ link: CADisplayLink) {
        let began = began ?? link.timestamp
        self.began = began
        guard !step(link.targetTimestamp - began) else { return }
        link.invalidate()
        finished()
    }
}
