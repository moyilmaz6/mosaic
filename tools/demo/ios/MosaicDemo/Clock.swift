import Metal
import Mosaic
import ObjectiveC
import QuartzCore

struct Sample {
    var calls: [Double] = []
    var waits: [Double] = []
    var linkIntervals: [Double] = []
    var presents: [Double] = []
    var unpresented = 0
    var gpuFrames: [Int: Double] = [:]
    var gpuOutside = 0.0
    var began = 0.0
    var ended = 0.0
}

final class Clock: @unchecked Sendable {
    static let shared = Clock()

    private let lock = NSLock()
    private var recording = false
    private var window = 0
    private var frames = 0
    private var current: Int?
    private var sample = Sample()
    private var lastTickAt = 0.0
    private var waited = 0.0

    var lastTick: Double { lock.withLock { lastTickAt } }

    func start() {
        lock.withLock {
            window += 1
            frames = 0
            sample = Sample(began: CACurrentMediaTime())
            recording = true
        }
    }

    func pause() {
        lock.withLock {
            recording = false
            sample.ended = CACurrentMediaTime()
        }
    }

    func collect() -> Sample { lock.withLock { sample } }

    // Wraps the SDK's frame tick, Metal's command buffers and the layer's drawables; returns what could not be wrapped.
    func install() -> [String] {
        var missing: [String] = []
        if let ticker = tickerClass(), wrapTick(ticker) {} else { missing.append("tick") }
        if let queue = MTLCreateSystemDefaultDevice()?.makeCommandQueue(), let kind = object_getClass(queue) {
            for name in ["commandBuffer", "commandBufferWithUnretainedReferences"] where !wrapBuffer(kind, name) {
                missing.append(name)
            }
        } else {
            missing.append("commandBuffer")
        }
        if !wrapDrawable() { missing.append("nextDrawable") }
        return missing
    }

    private func tick(_ link: CADisplayLink, _ body: () -> Void) {
        let frame: Int? = lock.withLock {
            guard recording else { return nil }
            frames += 1
            return frames
        }
        lock.withLock {
            current = frame
            waited = 0
        }
        let begin = CACurrentMediaTime()
        body()
        let end = CACurrentMediaTime()
        lock.withLock {
            current = nil
            lastTickAt = end
            guard recording, frame != nil else { return }
            sample.calls.append(end - begin)
            sample.waits.append(waited)
            sample.linkIntervals.append(link.targetTimestamp - link.timestamp)
        }
    }

    private func tag() -> (window: Int, frame: Int?)? {
        lock.withLock { recording || current != nil ? (window, current) : nil }
    }

    private func made(_ buffer: MTLCommandBuffer) {
        guard let tag = tag() else { return }
        buffer.addCompletedHandler { [self] done in
            let took = done.gpuEndTime - done.gpuStartTime
            guard took > 0 else { return }
            lock.withLock {
                guard tag.window == window else { return }
                if let frame = tag.frame { sample.gpuFrames[frame, default: 0] += took } else { sample.gpuOutside += took }
            }
        }
    }

    private func made(_ drawable: MTLDrawable, after took: Double) {
        lock.withLock { waited += took }
        #if !targetEnvironment(simulator)
            guard let tag = tag(), tag.frame != nil else { return }
            drawable.addPresentedHandler { [self] shown in
                let at = shown.presentedTime
                lock.withLock {
                    guard tag.window == window else { return }
                    if at > 0 { sample.presents.append(at) } else { sample.unpresented += 1 }
                }
            }
        #endif
    }

    private func tickerClass() -> AnyClass? {
        guard let image = class_getImageName(MapView.self) else { return nil }
        var count: UInt32 = 0
        guard let names = objc_copyClassNamesForImage(image, &count) else { return nil }
        defer { free(names) }
        for at in 0..<Int(count) {
            let name = String(cString: names[at])
            guard name.contains("6Mosaic"), name.hasSuffix("6Ticker"), let kind = objc_lookUpClass(names[at]) else {
                continue
            }
            return kind
        }
        return nil
    }

    private func wrapTick(_ kind: AnyClass) -> Bool {
        typealias Tick = @convention(c) (AnyObject, Selector, CADisplayLink) -> Void
        let selector = NSSelectorFromString("tick:")
        guard let method = class_getInstanceMethod(kind, selector) else { return false }
        let call = unsafeBitCast(method_getImplementation(method), to: Tick.self)
        let block: @convention(block) (AnyObject, CADisplayLink) -> Void = { this, link in
            Clock.shared.tick(link) { call(this, selector, link) }
        }
        method_setImplementation(method, imp_implementationWithBlock(unsafeBitCast(block, to: AnyObject.self)))
        return true
    }

    private func wrapBuffer(_ kind: AnyClass, _ name: String) -> Bool {
        wrapMaker(kind, name) { made, _ in
            if let buffer = made as? MTLCommandBuffer { Clock.shared.made(buffer) }
        }
    }

    private func wrapDrawable() -> Bool {
        wrapMaker(CAMetalLayer.self, "nextDrawable") { made, took in
            if let drawable = made as? MTLDrawable { Clock.shared.made(drawable, after: took) }
        }
    }

    private func wrapMaker(_ kind: AnyClass, _ name: String, _ watch: @escaping (AnyObject, Double) -> Void) -> Bool {
        typealias Make = @convention(c) (AnyObject, Selector) -> AnyObject?
        let selector = NSSelectorFromString(name)
        guard let method = class_getInstanceMethod(kind, selector) else { return false }
        let call = unsafeBitCast(method_getImplementation(method), to: Make.self)
        let block: @convention(block) (AnyObject) -> AnyObject? = { this in
            let begin = CACurrentMediaTime()
            let made = call(this, selector)
            if let made { watch(made, CACurrentMediaTime() - begin) }
            return made
        }
        method_setImplementation(method, imp_implementationWithBlock(unsafeBitCast(block, to: AnyObject.self)))
        return true
    }
}
