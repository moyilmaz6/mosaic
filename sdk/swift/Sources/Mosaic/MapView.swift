import CoreText
import MosaicCore
import UIKit
import os

public final class MapView: UIView {
    public var tiles: URL? {
        didSet {
            archive += 1
            tilesReported = false
            if let core { mosaic_reset_tiles(core) }
            wake()
        }
    }

    public var look: URL? {
        didSet { loadLook() }
    }

    public var borderView: String? {
        didSet { applyBorderView() }
    }

    public var light: Double = 1 {
        didSet { applyLight() }
    }

    public var languages: [String] = [] {
        didSet { applyLanguages() }
    }

    public var camera: Camera {
        get { core.map { Camera(mosaic_camera($0)) } ?? held }
        set {
            held = newValue
            if let core { mosaic_set_camera(core, newValue.core) }
            wake()
        }
    }

    public var images: [String: PinImage] = [:] {
        didSet {
            guard let columns = ImageColumns(images, refused: report) else { return }
            imageColumns = columns
            applyImages()
        }
    }

    public var pins: [Pin] = [] {
        didSet { applyPins() }
    }

    public var bubble: Bubble? {
        didSet { applyBubble() }
    }

    public var pinsFromZoom: Double = 0 {
        didSet { applyPinsFromZoom() }
    }

    public var onPinTap: ((String) -> Void)?
    public var onMapTap: ((Double, Double) -> Void)?
    public var onCameraMove: ((Camera) -> Void)?
    public var onPictureWanted: ((String) -> Void)?
    public var onReport: ((String) -> Void)?

    public var backend: String {
        core.map { string(mosaic_backend($0)) } ?? ""
    }

    nonisolated(unsafe) private var core: OpaquePointer?
    nonisolated(unsafe) private var link: CADisplayLink?
    private var held = Camera(lon: 0, lat: 0, zoom: 0, bearing: 0, tilt: 0)
    private var style: String?
    private var archive = 0
    private var tilesReported = false
    private var looks = 0
    private var failedSize: (UInt32, UInt32)?
    private var imageColumns = ImageColumns()
    private var asleep = false
    private var pointers: [ObjectIdentifier: UInt32] = [:]
    private var lastPointer: UInt32 = 0

    public override class var layerClass: AnyClass { CAMetalLayer.self }

    public override init(frame: CGRect) {
        super.init(frame: frame)
        setUp()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        setUp()
    }

    deinit {
        link?.invalidate()
        if let core { mosaic_destroy(core) }
    }

    public func flyTo(_ camera: Camera) {
        held = camera
        if let core { mosaic_fly_to(core, camera.core) }
        wake()
    }

    public func setPicture(_ name: String, _ image: UIImage) {
        guard let core else { return }
        guard let (width, height, pixels) = straightPixels(image) else {
            return report("picture: \(name) has no pixels")
        }
        withText(name) { mosaic_set_picture(core, $0, width, height, pixels) }
        wake()
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        let scale = traitCollection.displayScale
        if contentScaleFactor != scale { contentScaleFactor = scale }
        let width = UInt32((bounds.width * scale).rounded())
        let height = UInt32((bounds.height * scale).rounded())
        guard width > 0, height > 0 else { return }
        if let core {
            mosaic_resize(core, width, height, Float(scale))
            wake()
        } else if failedSize.map({ $0 != (width, height) }) ?? true {
            start(width, height, Float(scale))
        }
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { link?.isPaused = true } else { wake() }
    }

    public override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            lastPointer &+= 1
            pointers[ObjectIdentifier(touch)] = lastPointer
            let at = position(touch)
            if let core { mosaic_press(core, lastPointer, at.x, at.y, touch.timestamp) }
        }
        wake()
    }

    public override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            guard let pointer = pointers[ObjectIdentifier(touch)] else { continue }
            let at = position(touch)
            if let core { mosaic_drag(core, pointer, at.x, at.y, touch.timestamp) }
        }
        wake()
    }

    public override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            guard let pointer = pointers.removeValue(forKey: ObjectIdentifier(touch)) else { continue }
            let at = position(touch)
            if let core { mosaic_release(core, pointer, at.x, at.y, touch.timestamp) }
        }
        wake()
    }

    public override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            guard let pointer = pointers.removeValue(forKey: ObjectIdentifier(touch)) else { continue }
            if let core { mosaic_cancel(core, pointer) }
        }
        wake()
    }

    private func setUp() {
        isOpaque = true
        isMultipleTouchEnabled = true
        let link = CADisplayLink(target: Ticker(self), selector: #selector(Ticker.tick(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.isPaused = true
        link.add(to: .main, forMode: .common)
        self.link = link
        let center = NotificationCenter.default
        center.addObserver(
            self, selector: #selector(enteredBackground), name: UIApplication.didEnterBackgroundNotification,
            object: nil)
        center.addObserver(
            self, selector: #selector(enteringForeground), name: UIApplication.willEnterForegroundNotification,
            object: nil)
    }

    @objc private func enteredBackground() {
        asleep = true
        link?.isPaused = true
    }

    @objc private func enteringForeground() {
        asleep = false
        wake()
    }

    private func start(_ width: UInt32, _ height: UInt32, _ scale: Float) {
        var reason = [UInt8](repeating: 0, count: 512)
        let layer = Unmanaged.passUnretained(self.layer).toOpaque()
        guard let made = mosaic_create(layer, width, height, scale, &reason, reason.count) else {
            failedSize = (width, height)
            return report("map: " + String(decoding: reason.prefix { $0 != 0 }, as: UTF8.self))
        }
        failedSize = nil
        core = made
        if let style { withText(style) { mosaic_set_style(made, $0) } }
        applyBorderView()
        applyLight()
        applyLanguages()
        mosaic_set_camera(made, held.core)
        applyPinsFromZoom()
        applyImages()
        applyPins()
        applyBubble()
        wake()
    }

    private func wake() {
        guard core != nil, window != nil, !asleep else { return }
        link?.isPaused = false
    }

    fileprivate func tick(_ link: CADisplayLink) {
        guard let core else { return }
        link.isPaused = !mosaic_frame(core, link.timestamp) || window == nil
        fetchWanted(core)
        handEvents()
    }

    private func fetchWanted(_ core: OpaquePointer) {
        var ranges = [MosaicRange](repeating: MosaicRange(), count: 64)
        var count = 0
        repeat {
            count = mosaic_requests(core, &ranges, ranges.count)
            if let tiles { ranges[..<count].forEach { fetch($0, from: tiles) } }
        } while count == ranges.count
    }

    private func handEvents() {
        var event = MosaicEvent()
        while let core, mosaic_next_event(core, &event) {
            let text = string(event.text)
            switch Int(event.kind) {
            case MOSAIC_PIN_TAP: onPinTap?(text)
            case MOSAIC_MAP_TAP: onMapTap?(event.lon, event.lat)
            case MOSAIC_CAMERA:
                held = Camera(event.camera)
                onCameraMove?(held)
            case MOSAIC_REPORT: report(text)
            case MOSAIC_PICTURE_WANTED: onPictureWanted?(text)
            case MOSAIC_FONT_WANTED: askFont(text)
            case MOSAIC_ICON_WANTED: askIcon(text)
            case MOSAIC_MODEL_WANTED: askModel(text)
            case MOSAIC_DEVICE_FONT_WANTED:
                answerDeviceFont(
                    core, UInt32(event.lon), sample: text, detail: string(event.detail), weight: event.lat,
                    italic: event.camera.lon == 1)
            default: break
            }
        }
    }

    private func fetch(_ range: MosaicRange, from url: URL) {
        let archive = self.archive
        let done: @Sendable (Result<Data, Failure>) -> Void = { [weak self] got in
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.arrived(range, got, url, archive) }
            }
        }
        guard range.len > 0 else { return done(.success(Data())) }
        if url.isFileURL {
            DispatchQueue.global(qos: .userInitiated).async {
                done(Self.read(range, from: url))
            }
            return
        }
        var request = URLRequest(url: url)
        request.setValue("bytes=\(range.offset)-\(range.offset + range.len - 1)", forHTTPHeaderField: "Range")
        URLSession.shared.dataTask(with: request) { data, response, error in
            guard let data, error == nil, let response = response as? HTTPURLResponse else {
                return done(.failure(Failure(error?.localizedDescription ?? "no response")))
            }
            switch response.statusCode {
            case 206: done(.success(data))
            case 200:
                let start = Int(clamping: range.offset)
                let end = Int(clamping: range.offset + range.len)
                done(.success(data.count > start ? data.subdata(in: start..<min(end, data.count)) : Data()))
            default: done(.failure(Failure("status \(response.statusCode)")))
            }
        }.resume()
    }

    private nonisolated static func read(_ range: MosaicRange, from url: URL) -> Result<Data, Failure> {
        do {
            let file = try FileHandle(forReadingFrom: url)
            defer { try? file.close() }
            try file.seek(toOffset: range.offset)
            return .success(try file.read(upToCount: Int(clamping: range.len)) ?? Data())
        } catch {
            return .failure(Failure(error.localizedDescription))
        }
    }

    private func arrived(_ range: MosaicRange, _ got: Result<Data, Failure>, _ url: URL, _ archive: Int) {
        guard archive == self.archive, let core else { return }
        guard case .success(let bytes) = got else {
            if case .failure(let failure) = got, !tilesReported {
                tilesReported = true
                report("tiles \(url.absoluteString) bytes \(range.offset)+\(range.len): \(failure.why)")
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                MainActor.assumeIsolated {
                    guard let self, archive == self.archive, let core = self.core else { return }
                    mosaic_fail(core, range)
                    self.wake()
                }
            }
            return
        }
        bytes.withUnsafeBytes {
            mosaic_deliver(core, range, $0.bindMemory(to: UInt8.self).baseAddress, $0.count)
        }
        wake()
    }

    private func loadLook() {
        looks += 1
        guard let look else { return }
        let looks = self.looks
        let url = look.appendingPathComponent("style.toml")
        lookFile(url) { [weak self] got in self?.loaded(got, url, looks) }
    }

    private func loaded(_ got: Result<Data, Failure>, _ url: URL, _ looks: Int) {
        guard looks == self.looks else { return }
        let place = url.isFileURL ? url.path : url.absoluteString
        let text: String
        switch got {
        case .failure(let failure): return report("look: \(place): \(failure.why)")
        case .success(let data):
            guard let read = String(data: data, encoding: .utf8) else {
                return report("look: \(place) is not UTF-8")
            }
            text = read
        }
        style = text
        if let core { withText(text) { mosaic_set_style(core, $0) } }
        wake()
    }

    private func lookFile(_ url: URL, _ arrived: @escaping @MainActor (Result<Data, Failure>) -> Void) {
        let done: @Sendable (Result<Data, Failure>) -> Void = { got in
            DispatchQueue.main.async {
                MainActor.assumeIsolated { arrived(got) }
            }
        }
        if url.isFileURL {
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    done(.success(try Data(contentsOf: url, options: .alwaysMapped)))
                } catch {
                    done(.failure(Failure(error.localizedDescription)))
                }
            }
            return
        }
        URLSession.shared.dataTask(with: url) { data, response, error in
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard let data, error == nil, status == 200 else {
                return done(.failure(Failure(error?.localizedDescription ?? "status \(status)")))
            }
            done(.success(data))
        }.resume()
    }

    private func askFont(_ name: String) {
        let looks = self.looks
        guard let look else { return fontArrived(name, .failure(Failure("no look")), looks) }
        lookFile(look.appendingPathComponent("fonts/\(name)")) { [weak self] got in
            self?.fontArrived(name, got, looks)
        }
    }

    private func fontArrived(_ name: String, _ got: Result<Data, Failure>, _ looks: Int) {
        guard looks == self.looks, let core else { return }
        switch got {
        case .success(let data):
            let data = data as NSData
            os_log("mosaic: font %{public}@, %d bytes", name, data.length)
            let keep = Unmanaged.passRetained(data).toOpaque()
            let bytes = data.bytes.assumingMemoryBound(to: UInt8.self)
            withText(name) { mosaic_set_font(core, $0, bytes, data.length, keep, releaseKept) }
        case .failure(let failure):
            os_log("mosaic: font %{public}@: %{public}@", name, failure.why)
            withText(name) { mosaic_set_font(core, $0, nil, 0, nil, nil) }
        }
        wake()
    }

    private func askModel(_ name: String) {
        let looks = self.looks
        guard let look else { return modelArrived(name, .failure(Failure("no look")), looks) }
        lookFile(look.appendingPathComponent("models/\(name)")) { [weak self] got in
            self?.modelArrived(name, got, looks)
        }
    }

    private func modelArrived(_ name: String, _ got: Result<Data, Failure>, _ looks: Int) {
        guard looks == self.looks, let core else { return }
        let data = try? got.get()
        withText(name) { text in
            guard let data else { return mosaic_set_model(core, text, nil, 0) }
            data.withUnsafeBytes {
                mosaic_set_model(core, text, $0.bindMemory(to: UInt8.self).baseAddress, $0.count)
            }
        }
        wake()
    }

    private func askIcon(_ name: String) {
        let n = min(3, max(1, Int(traitCollection.displayScale.rounded())))
        let looks = self.looks
        guard let look else { return iconArrived(name, .failure(Failure("no look")), looks) }
        lookFile(look.appendingPathComponent("icons/\(name)@\(n)x.png")) { [weak self] got in
            self?.iconArrived(name, got, looks)
        }
    }

    private func iconArrived(_ name: String, _ got: Result<Data, Failure>, _ looks: Int) {
        guard looks == self.looks, let core else { return }
        let image = (try? got.get()).flatMap { UIImage(data: $0) }
        withText(name) { text in
            guard let (width, height, pixels) = image.flatMap(straightPixels) else {
                return mosaic_set_icon(core, text, 0, 0, nil)
            }
            mosaic_set_icon(core, text, width, height, pixels)
        }
        wake()
    }

    private func answerDeviceFont(
        _ core: OpaquePointer, _ id: UInt32, sample: String, detail: String, weight: Double, italic: Bool
    ) {
        let parts = detail.split(separator: " ", maxSplits: 1)
        let language = parts.count > 1 ? String(parts[1]) as CFString : nil
        let base = UIFont.systemFont(ofSize: 17, weight: systemWeight(weight)) as CTFont
        let traits = CTFontSymbolicTraits.traitItalic
        let styled = italic ? CTFontCreateCopyWithSymbolicTraits(base, 0, nil, traits, traits) ?? base : base
        let range = CFRange(location: 0, length: (sample as NSString).length)
        let font = CTFontCreateForStringWithLanguage(styled, sample as CFString, range, language)
        let name = CTFontCopyPostScriptName(font) as String
        guard let url = CTFontCopyAttribute(font, kCTFontURLAttribute) as? URL,
            let data = try? NSData(contentsOf: url, options: .alwaysMapped)
        else {
            os_log("mosaic: device font %{public}@: %{public}@ has no readable file", detail, name)
            withText("") { mosaic_set_device_font(core, id, nil, 0, 0, $0, 0, nil, nil, nil, nil) }
            return wake()
        }
        let variation = (CTFontCopyVariation(font) as? [NSNumber: NSNumber]) ?? [:]
        let axes = variation.sorted { $0.key.uint32Value < $1.key.uint32Value }
        os_log("mosaic: device font %{public}@: %{public}@ %{public}@", detail, name, url.path)
        let keep = Unmanaged.passRetained(data).toOpaque()
        let bytes = data.bytes.assumingMemoryBound(to: UInt8.self)
        withText(name) {
            mosaic_set_device_font(
                core, id, bytes, data.length, 0, $0, axes.count, axes.map { $0.key.uint32Value },
                axes.map { $0.value.floatValue }, keep, releaseKept)
        }
        wake()
    }

    private func applyBorderView() {
        guard let core else { return }
        withText(borderView ?? "") { mosaic_set_border_view(core, $0) }
        wake()
    }

    private func applyLight() {
        guard let core else { return }
        mosaic_set_light(core, Float(light))
        wake()
    }

    private func applyLanguages() {
        guard let core else { return }
        var tags = Strings()
        languages.forEach { tags.append($0) }
        mosaic_set_languages(core, tags.ends.count, tags.bytes, tags.ends)
        wake()
    }

    private func applyImages() {
        guard let core else { return }
        let c = imageColumns
        mosaic_set_images(core, c.names.ends.count, c.names.bytes, c.names.ends, c.sizes, c.anchors, c.pixels)
        wake()
    }

    private func applyPins() {
        guard let core else { return }
        var ids = Strings()
        var kinds = Strings()
        var pictures = Strings()
        var titles = Strings()
        for pin in pins {
            ids.append(pin.id)
            kinds.append(pin.image)
            pictures.append(pin.picture ?? "")
            titles.append(pin.title ?? "")
        }
        mosaic_set_pins(
            core, pins.count, ids.bytes, ids.ends, pins.map(\.lon), pins.map(\.lat), kinds.bytes, kinds.ends,
            pictures.bytes, pictures.ends, titles.bytes, titles.ends, pins.map { Float($0.importance) })
        wake()
    }

    private func applyBubble() {
        guard let core else { return }
        var digits = Strings()
        bubble?.digits.forEach { digits.append($0) }
        withText(bubble?.image ?? "") { mosaic_set_bubble(core, $0, digits.ends.count, digits.bytes, digits.ends) }
        wake()
    }

    private func applyPinsFromZoom() {
        guard let core else { return }
        mosaic_set_pins_from_zoom(core, pinsFromZoom)
        wake()
    }

    private func report(_ message: String) {
        guard let onReport else { return os_log("mosaic: %{public}@", type: .error, message) }
        onReport(message)
    }

    private func position(_ touch: UITouch) -> (x: Double, y: Double) {
        let at = touch.location(in: self)
        return (at.x * contentScaleFactor, at.y * contentScaleFactor)
    }
}

@MainActor
private final class Ticker: NSObject {
    weak var view: MapView?

    init(_ view: MapView) {
        self.view = view
    }

    @objc func tick(_ link: CADisplayLink) {
        view?.tick(link)
    }
}

private struct Strings {
    var bytes: [UInt8] = []
    var ends: [UInt32] = []

    mutating func append(_ text: String) {
        bytes += text.utf8
        ends.append(UInt32(bytes.count))
    }
}

private struct ImageColumns {
    var names = Strings()
    var sizes: [UInt32] = []
    var anchors: [Float] = []
    var pixels: [UInt8] = []

    init() {}

    init?(_ images: [String: PinImage], refused: (String) -> Void) {
        for (name, image) in images.sorted(by: { $0.key < $1.key }) {
            guard let (width, height, straight) = straightPixels(image.image) else {
                refused("images: \(name) cannot be read")
                return nil
            }
            names.append(name)
            sizes += [width, height]
            anchors += [Float(image.anchorX), Float(image.anchorY)]
            pixels += straight
        }
    }
}

private struct Failure: Error {
    let why: String

    init(_ why: String) {
        self.why = why
    }
}

private func releaseKept(_ keep: UnsafeMutableRawPointer?) {
    guard let keep else { return }
    Unmanaged<NSData>.fromOpaque(keep).release()
}

private func systemWeight(_ weight: Double) -> UIFont.Weight {
    let weights: [UIFont.Weight] = [.ultraLight, .thin, .light, .regular, .medium, .semibold, .bold, .heavy, .black]
    return weights[min(8, max(0, Int((weight / 100).rounded()) - 1))]
}

private func withText(_ text: String, _ body: (MosaicText) -> Void) {
    var text = text
    text.withUTF8 { body(MosaicText(ptr: $0.baseAddress, len: $0.count)) }
}

private func string(_ text: MosaicText) -> String {
    guard let ptr = text.ptr, text.len > 0 else { return "" }
    return String(decoding: UnsafeBufferPointer(start: ptr, count: text.len), as: UTF8.self)
}

private func straightPixels(_ image: UIImage) -> (UInt32, UInt32, [UInt8])? {
    guard let cg = image.cgImage else { return nil }
    let (width, height) = (cg.width, cg.height)
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
        guard
            let context = CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue)
        else { return false }
        context.setBlendMode(.copy)
        context.draw(cg, in: CGRect(x: 0, y: 0, width: width, height: height))
        return true
    }
    guard drawn else { return nil }
    pixels.withUnsafeMutableBufferPointer { p in
        for i in stride(from: 0, to: p.count, by: 4) {
            let a = Int(p[i + 3])
            guard a > 0, a < 255 else { continue }
            for c in i..<i + 3 {
                p[c] = UInt8(min(255, (Int(p[c]) * 255 + a / 2) / a))
            }
        }
    }
    return (UInt32(width), UInt32(height), pixels)
}
