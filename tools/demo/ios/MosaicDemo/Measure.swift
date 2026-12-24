import Mosaic
import UIKit

@MainActor
final class Measure {
    private let map: MapView
    private let resources: URL
    private let only: Set<String>
    private let glows: Int
    private let file: URL
    private var lines: [String] = []
    private var reports = 0
    private var current = ""
    private var task: Task<Void, Never>?

    init(map: MapView, resources: URL, look: URL, only: String, glows: Int) {
        self.map = map
        self.glows = glows
        self.resources = resources
        self.only = Set(only.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) })
        file = URL.documentsDirectory.appendingPathComponent("measure.txt")
        map.interactive = false
        map.languages = Locale.preferredLanguages
        map.look = look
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
                + "\(Int(map.bounds.height * scale)) hz=\(Int(hz)) thermal=\(thermal()) mem_mb=\(footprint()) "
                + "low_power=\(ProcessInfo.processInfo.isLowPowerModeEnabled) look=\(map.look?.lastPathComponent ?? "") "
                + "placed_shadows_from=\(map.placedShadowsFrom.map { f($0, 1) } ?? "look") "
                + "raised_triangle_limit=\(map.raisedTriangleLimit) glows=\(glows) "
                + "unwrapped=\(missing.joined(separator: ","))")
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
            map.glows = scattered(glows, around: run.view.camera)
            reports = 0
            let loaded = await settle()
            Clock.shared.start()
            await Mover.move(map, over: moveSeconds, along: run.view.path)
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
            "mem_mb=\(footprint())", "loaded_s=\(f(loaded.seconds, 1))\(loaded.quiet ? "" : "(still drawing)")", "thermal=\(thermal())",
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

    private func footprint() -> String {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        let status = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return status == KERN_SUCCESS ? f(Double(info.phys_footprint) / 1_048_576, 0) : "n/a"
    }

    private func machine() -> String {
        var info = utsname()
        uname(&info)
        return withUnsafeBytes(of: &info.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }
}

private let moveSeconds = 10.0
private let degreesPerSecond = 6.0
private let quietSeconds = 2.0
private let settleLimit = 30.0

private struct View {
    let key: String
    let camera: Camera
    var end: Camera?

    func path(_ elapsed: Double) -> Camera {
        var next = camera
        guard let end else {
            next.bearing += degreesPerSecond * elapsed
            return next
        }
        let k = min(elapsed / moveSeconds, 1)
        next.lon += (end.lon - camera.lon) * k
        next.lat += (end.lat - camera.lat) * k
        next.zoom += (end.zoom - camera.zoom) * k
        next.tilt += (end.tilt - camera.tilt) * k
        return next
    }
}

private struct Run {
    let view: View
    let archive: String
    let light: Double
}

// Flies down into streets whose tiles are not read yet.
private let dive = View(
    key: "dive", camera: Camera(lon: 12.4550, lat: 41.9050, zoom: 12.5, bearing: 0, tilt: 0),
    end: Camera(lon: 12.4924, lat: 41.8898, zoom: 17, bearing: 0, tilt: 58))
private let street = View(key: "street", camera: Camera(lon: 12.4605, lat: 41.9075, zoom: 17.6, bearing: 0, tilt: 60))
private let colosseum = View(
    key: "colosseum", camera: Camera(lon: 12.4924, lat: 41.8898, zoom: 17.2, bearing: 15, tilt: 58))
private let city = View(key: "city", camera: Camera(lon: 12.4790, lat: 41.8930, zoom: 15, bearing: 320, tilt: 60))
private let trees = View(key: "trees", camera: Camera(lon: 12.4912, lat: 41.8806, zoom: 16.5, bearing: 20, tilt: 55))
private let flat = View(key: "flat", camera: Camera(lon: 12.4790, lat: 41.8930, zoom: 13, bearing: 0, tilt: 0))
private let globe = View(key: "globe", camera: Camera(lon: 12, lat: 48, zoom: 2.5, bearing: 0, tilt: 0))

private let milanDuomo = View(key: "milan_duomo", camera: Camera(lon: 9.191, lat: 45.4648, zoom: 17.0, bearing: 20, tilt: 58))
private let milanTowers = View(key: "milan_towers", camera: Camera(lon: 9.1902, lat: 45.4851, zoom: 16.5, bearing: 200, tilt: 58))
private let milanCity = View(key: "milan_city", camera: Camera(lon: 9.185, lat: 45.47, zoom: 15, bearing: 320, tilt: 60))
private let milanPark = View(key: "milan_park", camera: Camera(lon: 9.1745, lat: 45.4745, zoom: 17.8, bearing: 220, tilt: 60))
private let sanSiro = View(key: "san_siro", camera: Camera(lon: 9.1239, lat: 45.4781, zoom: 16.5, bearing: 30, tilt: 58))
private let florenceDuomo = View(key: "florence_duomo", camera: Camera(lon: 11.2558, lat: 43.773, zoom: 17.2, bearing: 15, tilt: 58))
private let florenceCity = View(key: "florence_city", camera: Camera(lon: 11.2555, lat: 43.7705, zoom: 15, bearing: 320, tilt: 60))
private let veniceMarco = View(key: "venice_marco", camera: Camera(lon: 12.3397, lat: 45.4343, zoom: 17.2, bearing: 15, tilt: 58))
private let veniceCity = View(key: "venice_city", camera: Camera(lon: 12.339, lat: 45.434, zoom: 15, bearing: 320, tilt: 60))
private let naplesPlebiscito = View(key: "naples_plebiscito", camera: Camera(lon: 14.25, lat: 40.837, zoom: 16.5, bearing: 20, tilt: 58))
private let naplesCity = View(key: "naples_city", camera: Camera(lon: 14.247, lat: 40.836, zoom: 15, bearing: 320, tilt: 60))

private let runs: [Run] = [
    ("rome.pmtiles", [dive, street, colosseum, city, trees, flat]),
    ("milan.pmtiles", [milanDuomo, milanTowers, milanCity, sanSiro, milanPark]),
    ("florence.pmtiles", [florenceDuomo, florenceCity]),
    ("venice.pmtiles", [veniceMarco, veniceCity]),
    ("naples.pmtiles", [naplesPlebiscito, naplesCity]),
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
private final class Mover: NSObject {
    private let step: (Double) -> Bool
    private let finished: () -> Void
    private var began: Double?

    private init(step: @escaping (Double) -> Bool, finished: @escaping () -> Void) {
        self.step = step
        self.finished = finished
    }

    static func move(_ map: MapView, over seconds: Double, along path: @escaping (Double) -> Camera) async {
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            let mover = Mover(
                step: { elapsed in
                    map.camera = path(elapsed)
                    return elapsed < seconds
                },
                finished: { done.resume() })
            let link = CADisplayLink(target: mover, selector: #selector(tick(_:)))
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
