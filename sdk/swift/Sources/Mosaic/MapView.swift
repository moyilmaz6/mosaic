import CoreText
import MosaicCore
import UIKit
import os

public final class MapView: UIView {
    public var tiles: URL? {
        didSet { resting ? tryAgain() : applyTiles() }
    }

    public var look: URL? {
        didSet { resting ? tryAgain() : applyLook() }
    }

    public var borderView: String? {
        didSet { applyBorderView() }
    }

    public var light: Double = 1 {
        didSet { applyLight() }
    }

    private var ownGround: UIColor?

    // Shown until the look has loaded, then where no tile has come yet; until set, black and then the look's globe.
    public var ground: UIColor {
        get { ownGround ?? .black }
        set {
            ownGround = newValue
            backgroundColor = newValue
            applyGround()
        }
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
            guard let columns = ImageColumns(images, kept: &imagePixels, refused: { self.report(.pins, $0) }) else { return }
            imageColumns = columns
            applyImages()
        }
    }

    public var pins: [Pin] = [] {
        didSet { applyPins() }
    }

    public var markers: [Marker] = [] {
        didSet { applyMarkers() }
    }

    // Drawn over the ground, under labels, pins and markers.
    public var glows: [Glow] = [] {
        didSet { applyGlows() }
    }

    // Times every glow's size by the camera's zoom; empty: 1.
    public var glowScale: [GlowStop] = [] {
        didSet { applyGlowScale() }
    }

    // Binary glTF files by name, for model markers.
    public var models: [String: Data] = [:] {
        didSet { applyModels() }
    }

    public var bubble: Bubble? {
        didSet { applyBubble() }
    }

    public var pinsFromZoom: Double = 0 {
        didSet { applyPinsFromZoom() }
    }

    // The zoom at placed models (trees) from which they cast shadows, 0 to 24; nil takes the look's.
    public var placedShadowsFrom: Double? {
        didSet { applyPlacedShadowsFrom() }
    }

    // The most triangles a frame draws of the tiles' raised layers, nearest first.
    public var raisedTriangleLimit: Int = 2_000_000 {
        didSet { applyRaisedTriangleLimit() }
    }

    public var interactive = true {
        didSet { applySwitches() }
    }

    public var rotates = true {
        didSet { applySwitches() }
    }

    public var tilts = true {
        didSet { applySwitches() }
    }

    public var minZoom: Double = 0 {
        didSet { applyLimits() }
    }

    public var maxZoom: Double = 22 {
        didSet { applyLimits() }
    }

    public var cameraBounds: Bounds? {
        didSet { applyLimits() }
    }

    // Every gesture, inertia, camera-move and transition value, set whole; one that is not valid is reported and the one before kept.
    public var feel = Feel() {
        didSet { applyFeel() }
    }

    public var onPinTap: ((String) -> Void)?
    public var onMarkerTap: ((String) -> Void)?
    public var onMapTap: ((Double, Double) -> Void)?
    public var onCameraMove: ((CameraMove) -> Void)?
    public var onPictureWanted: ((String) -> Void)?
    public var onCredits: (([Credit]) -> Void)?

    // The archive's credits, one per source its bake used; empty until it arrives.
    public private(set) var credits: [Credit] = []
    public var onReport: ((ReportKind, String) -> Void)?

    public var backend: String {
        core.map { string(mosaic_backend($0)) } ?? ""
    }

    private var core: OpaquePointer?
    private var link: CADisplayLink?
    private var timer: DispatchSourceTimer?
    private let loader = Loader()
    private var held = Camera(lon: 0, lat: 0, zoom: 0, bearing: 0, tilt: 0)
    private var failedSize: (UInt32, UInt32)?
    private var imageColumns = ImageColumns()
    private var imagePixels: [String: ImagePixels] = [:]
    private var asleep = false
    private var destroyed = false
    private var creating = false
    private var starts: UInt64 = 0
    private var losses: [Double] = []
    private var resting = false
    private var rebuild: Task<Void, Never>?
    private var pointers: [ObjectIdentifier: UInt32] = [:]
    private var lastPointer: UInt32 = 0
    private var elements: [Element] = []

    public override var accessibilityElements: [Any]? {
        get { elements }
        set {}
    }

    public override class var layerClass: AnyClass { CAMetalLayer.self }

    public override init(frame: CGRect) {
        super.init(frame: frame)
        setUp()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        setUp()
    }

    isolated deinit {
        destroy()
    }

    // `duration` in seconds, at most the feel's longest move; 0 moves at once; nil takes a time from the distance. `curve` for this move, nil: the feel's move curve.
    public func flyTo(_ camera: Camera, duration: Double? = nil, curve: Curve? = nil) {
        held = camera
        if let core {
            let numbers = curve?.numbers ?? []
            numbers.withUnsafeBufferPointer { c in
                let c = curve == nil ? nil : c.baseAddress
                if var duration { mosaic_fly_to(core, camera.core, &duration, c) } else { mosaic_fly_to(core, camera.core, nil, c) }
            }
        }
        wake()
    }

    // In points from the top left, with the camera the map draws with; nil off the globe or before the view has a size.
    public func placeAt(x: Double, y: Double) -> Place? {
        var (lon, lat) = (0.0, 0.0)
        let found = withSight { mosaic_place_at(core, $0, x, y, &lon, &lat) }
        return found ? Place(lon: lon, lat: lat) : nil
    }

    // In points from the top left; nil out of sight or before the view has a size.
    public func pointOf(lon: Double, lat: Double) -> ScreenPoint? {
        var (x, y) = (0.0, 0.0)
        let found = withSight { mosaic_point_of(core, $0, lon, lat, &x, &y) }
        return found ? ScreenPoint(x: x, y: y) : nil
    }

    // The camera that shows the box inside the view less `padding`, at the current bearing and tilt unless given.
    public func cameraFor(
        _ bounds: Bounds, padding: Padding = Padding(), bearing: Double? = nil, tilt: Double? = nil
    ) -> Camera? {
        var box = MosaicBounds(west: bounds.west, south: bounds.south, east: bounds.east, north: bounds.north)
        return cameraFor([], &box, padding, bearing, tilt)
    }

    // The camera that shows the places inside the view less `padding`, at the current bearing and tilt unless given.
    public func cameraFor(
        _ places: [Place], padding: Padding = Padding(), bearing: Double? = nil, tilt: Double? = nil
    ) -> Camera? {
        cameraFor(places, nil, padding, bearing, tilt)
    }

    public func setPicture(_ name: String, _ image: UIImage) {
        guard let core else { return }
        guard let (width, height, pixels) = straightPixels(image) else {
            return report(.pins, "picture: \(name) has no pixels")
        }
        withText(name) { mosaic_set_picture(core, $0, width, height, pixels) }
        wake()
    }

    // Stops every fetch, timer and listener and frees the map; the view draws nothing more.
    public func destroy() {
        guard !destroyed else { return }
        destroyed = true
        rebuild?.cancel()
        rebuild = nil
        stop()
        loader.close()
        link?.invalidate()
        link = nil
        NotificationCenter.default.removeObserver(self)
    }

    public override func layoutSubviews() {
        super.layoutSubviews()
        let scale = traitCollection.displayScale
        if contentScaleFactor != scale { contentScaleFactor = scale }
        guard let (width, height) = pixelSize() else { return }
        if let core {
            mosaic_resize(core, width, height, Float(scale))
            wake()
        } else if !destroyed, !resting, failedSize.map({ $0 != (width, height) }) ?? true {
            start(width, height, Float(scale))
        }
    }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            link?.isPaused = true
        } else {
            tryAgain()
            wake()
        }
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

    // Keeps a sheet, a scrolling page or iOS's swipe back from anywhere from taking the map's drags; a swipe from the screen's edge still goes back.
    public override func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        guard interactive, recognizer is UIPanGestureRecognizer else { return true }
        if #available(iOS 26, *), let stack = recognizer.view?.next as? UINavigationController,
            recognizer === stack.interactiveContentPopGestureRecognizer
        {
            return false
        }
        return recognizer is UIScreenEdgePanGestureRecognizer
    }

    private func setUp() {
        isOpaque = true
        isMultipleTouchEnabled = true
        accessibilityContainerType = .semanticGroup
        let link = CADisplayLink(target: Ticker(self), selector: #selector(Ticker.tick(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.isPaused = true
        link.add(to: .main, forMode: .common)
        self.link = link
        loader.arrived = { [weak self] id, outcome in self?.arrived(id, outcome) }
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

    private func pixelSize() -> (UInt32, UInt32)? {
        let scale = traitCollection.displayScale
        let width = UInt32((bounds.width * scale).rounded())
        let height = UInt32((bounds.height * scale).rounded())
        return width > 0 && height > 0 ? (width, height) : nil
    }

    private func start(_ width: UInt32, _ height: UInt32, _ scale: Float) {
        guard !creating else { return }
        creating = true
        let token = starts
        let creation = Creation(layer: layer)
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            var made = creation
            var reason = [UInt8](repeating: 0, count: 512)
            let layer = Unmanaged.passUnretained(made.layer).toOpaque()
            made.core = mosaic_create(layer, width, height, scale, &reason, reason.count)
            made.reason = String(decoding: reason.prefix { $0 != 0 }, as: UTF8.self)
            DispatchQueue.main.async { [made] in
                MainActor.assumeIsolated {
                    guard let self else {
                        if let core = made.core { mosaic_destroy(core) }
                        return
                    }
                    self.created(made, token, width, height)
                }
            }
        }
    }

    private func created(_ creation: Creation, _ token: UInt64, _ width: UInt32, _ height: UInt32) {
        guard token == starts else {
            if let core = creation.core { mosaic_destroy(core) }
            return
        }
        creating = false
        guard let made = creation.core else {
            failedSize = (width, height)
            setNeedsLayout()
            return report(.gpu, "map: " + creation.reason)
        }
        failedSize = nil
        core = made
        if let (width, height) = pixelSize() {
            mosaic_resize(made, width, height, Float(traitCollection.displayScale))
        }
        applyTiles()
        applyLook()
        applyBorderView()
        applyLight()
        applyGround()
        applyLanguages()
        applySwitches()
        applyFeel()
        applyLimits()
        mosaic_set_camera(made, held.core)
        applyPinsFromZoom()
        applyPlacedShadowsFrom()
        applyRaisedTriangleLimit()
        applyImages()
        applyPins()
        applyBubble()
        applyModels()
        applyMarkers()
        applyGlowScale()
        applyGlows()
        wake()
    }

    private func stop() {
        starts &+= 1
        creating = false
        loader.cancelAll()
        timer?.cancel()
        timer = nil
        if let core { mosaic_destroy(core) }
        core = nil
    }

    private func restart() {
        stop()
        guard let (width, height) = pixelSize() else { return }
        start(width, height, Float(traitCollection.displayScale))
    }

    private func lost() {
        stop()
        let now = CACurrentMediaTime()
        losses = losses.filter { now - $0 < lossWindow } + [now]
        resting = true
        guard losses.count < mostLosses else {
            return report(
                .gpu,
                "gpu: the device was lost \(losses.count) times within a minute, so the map stops until tiles or look "
                    + "is set again or the view comes back to the window")
        }
        let wait = pow(2, Double(losses.count - 1))
        rebuild = Task { [weak self] in
            try? await Task.sleep(for: .seconds(wait))
            guard !Task.isCancelled, let self else { return }
            self.rebuild = nil
            self.resting = false
            self.restart()
        }
    }

    private func tryAgain() {
        guard resting, rebuild == nil, !destroyed else { return }
        losses = []
        resting = false
        restart()
    }

    private func withSight<T>(_ body: (UnsafePointer<MosaicSight>?) -> T) -> T {
        guard let (width, height) = pixelSize() else { return body(nil) }
        let b = cameraBounds ?? Bounds(west: 0, south: 0, east: 0, north: 0)
        return feel.numbers.withUnsafeBufferPointer { numbers in
            var sight = MosaicSight(
                camera: held.core, min_zoom: minZoom, max_zoom: maxZoom,
                bounds: MosaicBounds(west: b.west, south: b.south, east: b.east, north: b.north),
                bounded: cameraBounds != nil, width: width, height: height,
                scale: Float(traitCollection.displayScale), feel: numbers.baseAddress, feel_len: numbers.count)
            return withUnsafePointer(to: &sight) { body($0) }
        }
    }

    private func wake() {
        guard core != nil, window != nil, !asleep else { return }
        link?.isPaused = false
    }

    fileprivate func tick(_ link: CADisplayLink) {
        guard let core else { return }
        link.isPaused = !mosaic_frame(core, link.timestamp) || window == nil
        for at in 0..<mosaic_fetches(core) { loader.start(mosaic_fetch(core, at)) }
        for at in 0..<mosaic_cancels(core) { loader.cancel(mosaic_cancelled(core, at)) }
        for at in 0..<mosaic_device_font_asks(core) { answerDeviceFont(core, mosaic_device_font_ask(core, at)) }
        var count = 0
        if mosaic_credits(core, &count) {
            credits = (0..<count).map { at in
                let c = mosaic_credit(core, at)
                return Credit(text: string(c.text), link: string(c.link))
            }
            onCredits?(credits)
        }
        if mosaic_accessibles(core, &count) { updateElements(core, count) }
        handEvents(core)
        guard self.core == core else { return }
        scheduleWake(core)
    }

    private func scheduleWake(_ core: OpaquePointer) {
        timer?.cancel()
        timer = nil
        var at = 0.0
        guard mosaic_wake_at(core, &at) else { return }
        let timer = DispatchSource.makeTimerSource(queue: .main)
        timer.schedule(deadline: .now() + max(0, at - CACurrentMediaTime()))
        timer.setEventHandler { [weak self] in
            MainActor.assumeIsolated { self?.wake() }
        }
        timer.resume()
        self.timer = timer
    }

    private func handEvents(_ core: OpaquePointer) {
        for at in 0..<mosaic_events(core) {
            guard self.core == core else { return }
            let event = mosaic_event(core, at)
            let text = string(event.text)
            let n = event.numbers
            switch Int(event.kind) {
            case MOSAIC_PIN_TAP: onPinTap?(text)
            case MOSAIC_MAP_TAP: onMapTap?(n.0, n.1)
            case MOSAIC_CAMERA:
                held = Camera(lon: n.0, lat: n.1, zoom: n.2, bearing: n.3, tilt: n.4)
                let flags = Int(n.9)
                let region = Region(
                    bounds: Bounds(west: n.5, south: n.6, east: n.7, north: n.8), whole: flags & 1 != 0)
                onCameraMove?(
                    CameraMove(
                        camera: held, region: region, cause: flags & 2 != 0 ? .app : .person,
                        settled: flags & 4 != 0))
            case MOSAIC_REPORT: report(ReportKind(rawValue: string(event.detail)) ?? .map, text)
            case MOSAIC_PICTURE_WANTED: onPictureWanted?(text)
            case MOSAIC_MARKER_TAP: onMarkerTap?(text)
            case MOSAIC_LOST: lost()
            default: break
            }
        }
    }

    private func arrived(_ id: UInt64, _ outcome: Outcome) {
        guard let core else { return }
        switch outcome {
        case .bytes(let data, let tag):
            let deliver = { (tag: MosaicText) in
                data.withUnsafeBytes { mosaic_deliver(core, id, $0.bindMemory(to: UInt8.self).baseAddress, $0.count, tag) }
            }
            if let tag { withText(tag, deliver) } else { deliver(MosaicText(ptr: nil, len: 0)) }
        case .failed(let retry, let why):
            withText(why) { mosaic_fail(core, id, retry, $0) }
        case .missing(let why):
            withText(why) { mosaic_missing(core, id, $0) }
        case .whole:
            mosaic_whole(core, id)
        }
        wake()
    }

    private func answerDeviceFont(_ core: OpaquePointer, _ ask: MosaicDeviceFontAsk) {
        let id = ask.id
        let sample = string(ask.sample)
        let language = ask.language.ptr == nil ? nil : string(ask.language) as CFString
        let base = UIFont.systemFont(ofSize: 17, weight: systemWeight(Double(ask.weight))) as CTFont
        let traits = CTFontSymbolicTraits.traitItalic
        let styled = ask.italic ? CTFontCreateCopyWithSymbolicTraits(base, 0, nil, traits, traits) ?? base : base
        let range = CFRange(location: 0, length: (sample as NSString).length)
        let font = CTFontCreateForStringWithLanguage(styled, sample as CFString, range, language)
        let name = CTFontCopyPostScriptName(font) as String
        guard let url = CTFontCopyAttribute(font, kCTFontURLAttribute) as? URL,
            let data = try? NSData(contentsOf: url, options: .alwaysMapped)
        else {
            withText("") { mosaic_set_device_font(core, id, nil, 0, 0, $0, 0, nil, nil, nil, nil) }
            return wake()
        }
        let variation = (CTFontCopyVariation(font) as? [NSNumber: NSNumber]) ?? [:]
        let axes = variation.sorted { $0.key.uint32Value < $1.key.uint32Value }
        let keep = Unmanaged.passRetained(data).toOpaque()
        let bytes = data.bytes.assumingMemoryBound(to: UInt8.self)
        withText(name) {
            mosaic_set_device_font(
                core, id, bytes, data.length, 0, $0, axes.count, axes.map { $0.key.uint32Value },
                axes.map { $0.value.floatValue }, keep, releaseKept)
        }
        wake()
    }

    private func applyTiles() {
        guard let core else { return }
        withText(tiles?.absoluteURL.absoluteString ?? "") { mosaic_set_tiles(core, $0) }
        wake()
    }

    private func applyLook() {
        guard let core else { return }
        withText(look?.absoluteURL.absoluteString ?? "") { mosaic_set_look(core, $0) }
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

    private func applyGround() {
        guard let core, let ownGround else { return }
        mosaic_set_ground(core, UInt32(rgba(ownGround)))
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
        mosaic_set_images(
            core, c.names.ends.count, c.names.bytes, c.names.ends, c.sizes, c.anchors, c.margins, c.widths,
            c.pixels)
        wake()
    }

    private func applyPins() {
        guard let core else { return }
        var ids = Strings()
        var kinds = Strings()
        var pictures = Strings()
        var titles = Strings()
        var details = Strings()
        var labels = Strings()
        var smaller = Strings()
        for pin in pins {
            ids.append(pin.id)
            kinds.append(pin.image)
            pictures.append(pin.picture ?? "")
            titles.append(pin.title ?? "")
            details.append(pin.detail ?? "")
            labels.append(pin.accessibilityLabel ?? "")
            pin.smaller.forEach { smaller.append($0) }
        }
        mosaic_set_pins(
            core, pins.count, ids.bytes, ids.ends, pins.map(\.lon), pins.map(\.lat), kinds.bytes, kinds.ends,
            pictures.bytes, pictures.ends, titles.bytes, titles.ends, details.bytes, details.ends,
            pins.map { Float($0.importance) }, pins.map { Float($0.scale) }, 
            pins.map { UInt8(($0.groups ? 1 : 0) | ($0.quiet ? 2 : 0)) }, labels.bytes, labels.ends, smaller.bytes, smaller.ends, pins.map { UInt32($0.smaller.count) })
        wake()
    }

    private func updateElements(_ core: OpaquePointer, _ count: Int) {
        let old = Dictionary(elements.map { ($0.key, $0) }, uniquingKeysWith: { a, _ in a })
        var next: [Element] = []
        for at in 0..<count {
            let a = mosaic_accessible(core, at)
            let id = string(a.id)
            let (lon, lat, zoom) = (a.lon, a.lat, a.zoom)
            let key = "\(a.kind) \(id)"
            let element = old[key] ?? Element(container: self, key: key)
            element.accessibilityLabel = string(a.label)
            element.accessibilityIdentifier = id
            element.accessibilityTraits = .button
            element.accessibilityFrameInContainerSpace = CGRect(
                x: a.rect.0, y: a.rect.1, width: a.rect.2 - a.rect.0, height: a.rect.3 - a.rect.1)
            switch a.kind {
            case 0: element.activate = { [weak self] in self?.onPinTap?(id) }
            case 2: element.activate = { [weak self] in self?.onMarkerTap?(id) }
            default:
                element.activate = { [weak self] in
                    guard let self, let core = self.core else { return }
                    mosaic_open_bubble(core, lon, lat, zoom)
                    self.wake()
                }
            }
            next.append(element)
        }
        let changed = Set(next.map(\.key)) != Set(old.keys)
        elements = next
        if changed { UIAccessibility.post(notification: .layoutChanged, argument: nil) }
    }

    private func applyMarkers() {
        guard let core else { return }
        var ids = Strings()
        var names = Strings()
        var labels = Strings()
        var numbers: [Double] = []
        for marker in markers {
            ids.append(marker.id)
            labels.append(marker.accessibilityLabel ?? "")
            var (kind, radius, width, fill, outline) = (0, 0.0, 0.0, 0.0, 0.0)
            switch marker.shape {
            case .image(let name):
                names.append(name)
            case .model(let name):
                kind = 1
                names.append(name)
            case .circle(let r, let f, let o, let outlineWidth):
                (kind, radius, width, fill, outline) = (2, r, outlineWidth, rgba(f), rgba(o))
                names.append("")
            }
            let flags = kind | (marker.unit == .metres ? 4 : 0) | (marker.glides ? 8 : 0)
            numbers += [
                marker.lon, marker.lat, marker.size ?? .nan, marker.heading ?? .nan, radius, width, fill, outline,
                Double(flags),
            ]
        }
        mosaic_set_markers(
            core, markers.count, ids.bytes, ids.ends, names.bytes, names.ends, labels.bytes, labels.ends, numbers)
        wake()
    }

    private func applyGlows() {
        guard let core else { return }
        var ids = Strings()
        var numbers: [Double] = []
        numbers.reserveCapacity(glows.count * 5)
        var colours: [UIColor: Double] = [:]
        for glow in glows {
            ids.append(glow.id)
            let colour = colours[glow.colour] ?? rgba(glow.colour)
            colours[glow.colour] = colour
            numbers.append(glow.lon)
            numbers.append(glow.lat)
            numbers.append(glow.size)
            numbers.append(glow.brightness)
            numbers.append(colour)
        }
        mosaic_set_glows(core, glows.count, ids.bytes, ids.ends, numbers)
        wake()
    }

    private func applyGlowScale() {
        guard let core else { return }
        let numbers = glowScale.flatMap { [$0.zoom, $0.scale] }
        mosaic_set_glow_scale(core, numbers, numbers.count)
        wake()
    }

    private func applyModels() {
        guard let core else { return }
        var names = Strings()
        var bytes: [UInt8] = []
        var ends: [UInt32] = []
        for (name, data) in models.sorted(by: { $0.key < $1.key }) {
            names.append(name)
            bytes += data
            ends.append(UInt32(bytes.count))
        }
        mosaic_set_marker_models(core, ends.count, names.bytes, names.ends, bytes, ends)
        wake()
    }

    private func applyBubble() {
        guard let core else { return }
        var digits = Strings()
        bubble?.digits.forEach { digits.append($0) }
        withText(bubble?.image ?? "") { image in
            withText(bubble?.accessibilityLabel ?? "") { label in
                mosaic_set_bubble(core, image, digits.ends.count, digits.bytes, digits.ends, label)
            }
        }
        wake()
    }

    private func applySwitches() {
        guard let core else { return }
        mosaic_set_interactive(core, interactive)
        mosaic_set_rotates(core, rotates)
        mosaic_set_tilts(core, tilts)
    }

    private func applyFeel() {
        guard let core else { return }
        let numbers = feel.numbers
        mosaic_set_feel(core, numbers, numbers.count)
        wake()
    }

    private func applyLimits() {
        guard let core else { return }
        if let bounds = cameraBounds {
            var box = MosaicBounds(west: bounds.west, south: bounds.south, east: bounds.east, north: bounds.north)
            mosaic_set_limits(core, minZoom, maxZoom, &box)
        } else {
            mosaic_set_limits(core, minZoom, maxZoom, nil)
        }
        wake()
    }

    private func cameraFor(
        _ places: [Place], _ box: UnsafePointer<MosaicBounds>?, _ padding: Padding, _ bearing: Double?,
        _ tilt: Double?
    ) -> Camera? {
        let pad = [padding.top, padding.left, padding.bottom, padding.right]
        var out = MosaicCamera()
        var (b, t) = (bearing ?? 0, tilt ?? 0)
        let found = withSight { sight in
            withUnsafePointer(to: &b) { bp in
                withUnsafePointer(to: &t) { tp in
                    mosaic_camera_for(
                        core, sight, places.count, places.map(\.lon), places.map(\.lat), box, pad,
                        bearing == nil ? nil : bp, tilt == nil ? nil : tp, &out)
                }
            }
        }
        return found ? Camera(out) : nil
    }

    private func rgba(_ colour: UIColor) -> Double {
        var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        colour.resolvedColor(with: traitCollection).getRed(&r, green: &g, blue: &b, alpha: &a)
        let byte = { (v: CGFloat) in UInt32((min(max(v, 0), 1) * 255).rounded()) }
        return Double(byte(r) << 24 | byte(g) << 16 | byte(b) << 8 | byte(a))
    }

    private func applyPinsFromZoom() {
        guard let core else { return }
        mosaic_set_pins_from_zoom(core, pinsFromZoom)
        wake()
    }

    private func applyPlacedShadowsFrom() {
        guard let core else { return }
        if var zoom = placedShadowsFrom { mosaic_set_placed_shadows_from(core, &zoom) } else { mosaic_set_placed_shadows_from(core, nil) }
        wake()
    }

    private func applyRaisedTriangleLimit() {
        guard let core else { return }
        guard let limit = UInt32(exactly: raisedTriangleLimit) else {
            return report(.map, "map: the raised triangle limit \(raisedTriangleLimit) is not from 0 to \(UInt32.max), so the one before is kept")
        }
        mosaic_set_raised_triangle_limit(core, limit)
        wake()
    }

    private func report(_ kind: ReportKind, _ message: String) {
        guard let onReport else { return os_log("mosaic: %{public}@", type: .error, message) }
        onReport(kind, message)
    }

    private func position(_ touch: UITouch) -> (x: Double, y: Double) {
        let at = touch.location(in: self)
        return (at.x * contentScaleFactor, at.y * contentScaleFactor)
    }
}

private let lossWindow = 60.0
private let mostLosses = 3

@MainActor
private final class Element: UIAccessibilityElement {
    let key: String
    var activate: @MainActor () -> Void = {}

    init(container: Any, key: String) {
        self.key = key
        super.init(accessibilityContainer: container)
    }

    override func accessibilityActivate() -> Bool {
        activate()
        return true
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

private struct Creation: @unchecked Sendable {
    let layer: CALayer
    var core: OpaquePointer?
    var reason = ""
}

private enum Outcome: Sendable {
    case bytes(Data, tag: String?)
    case failed(retry: Bool, why: String)
    case missing(why: String)
    case whole
}

@MainActor
private final class Flight {
    let id: UInt64
    let ranged: Bool
    var data = Data()
    var tag: String?
    var task: URLSessionTask?

    init(id: UInt64, ranged: Bool) {
        self.id = id
        self.ranged = ranged
    }
}

@MainActor
private final class Loader: NSObject, URLSessionDataDelegate {
    var arrived: @MainActor (UInt64, Outcome) -> Void = { _, _ in }
    private var session: URLSession?
    private var flights: [UInt64: Flight] = [:]
    private var tasks: [Int: Flight] = [:]

    func start(_ fetch: MosaicFetch) {
        let flight = Flight(id: fetch.id, ranged: fetch.ranged)
        flights[fetch.id] = flight
        let range = fetch.ranged ? (offset: fetch.range.offset, len: fetch.range.len) : nil
        guard let url = URL(string: string(fetch.url)) else {
            return finish(flight, .failed(retry: false, why: "not a URL"))
        }
        if url.isFileURL {
            DispatchQueue.global(qos: .userInitiated).async { [weak self] in
                let outcome = readFile(url, range)
                DispatchQueue.main.async {
                    MainActor.assumeIsolated { self?.finish(flight, outcome) }
                }
            }
            return
        }
        var request = URLRequest(url: url)
        if let range {
            request.setValue("bytes=\(range.offset)-\(range.offset + range.len - 1)", forHTTPHeaderField: "Range")
        }
        if fetch.fresh { request.setValue("no-cache", forHTTPHeaderField: "Cache-Control") }
        if fetch.if_range.ptr != nil { request.setValue(string(fetch.if_range), forHTTPHeaderField: "If-Range") }
        let session = self.session ?? URLSession(configuration: .default, delegate: self, delegateQueue: .main)
        self.session = session
        let task = session.dataTask(with: request)
        flight.task = task
        tasks[task.taskIdentifier] = flight
        task.resume()
    }

    func cancel(_ id: UInt64) {
        guard let flight = flights.removeValue(forKey: id) else { return }
        if let task = flight.task { tasks[task.taskIdentifier] = nil }
        flight.task?.cancel()
    }

    func cancelAll() {
        flights.values.forEach { $0.task?.cancel() }
        flights = [:]
        tasks = [:]
    }

    func close() {
        cancelAll()
        session?.invalidateAndCancel()
        session = nil
    }

    nonisolated func urlSession(
        _ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
        completionHandler: @escaping @Sendable (URLSession.ResponseDisposition) -> Void
    ) {
        let task = dataTask.taskIdentifier
        let http = response as? HTTPURLResponse
        let status = http?.statusCode
        let tag = http?.value(forHTTPHeaderField: "ETag")
        MainActor.assumeIsolated {
            guard let flight = tasks[task] else { return completionHandler(.cancel) }
            guard let status, let refused = refusal(status, ranged: flight.ranged) else {
                flight.tag = tag
                return completionHandler(.allow)
            }
            tasks[task] = nil
            completionHandler(.cancel)
            finish(flight, refused)
        }
    }

    nonisolated func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let task = dataTask.taskIdentifier
        MainActor.assumeIsolated { tasks[task]?.data.append(data) }
    }

    nonisolated func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        let task = task.taskIdentifier
        let why = error?.localizedDescription
        MainActor.assumeIsolated {
            guard let flight = tasks.removeValue(forKey: task) else { return }
            finish(flight, why.map { .failed(retry: true, why: $0) } ?? .bytes(flight.data, tag: flight.tag))
        }
    }

    private func finish(_ flight: Flight, _ outcome: Outcome) {
        guard flights[flight.id] === flight else { return }
        flights[flight.id] = nil
        arrived(flight.id, outcome)
    }
}

private func refusal(_ status: Int, ranged: Bool) -> Outcome? {
    switch status {
    case 200 where ranged: .whole
    case 200..<300: nil
    case 404: .missing(why: "status \(status)")
    case 408, 429: .failed(retry: true, why: "status \(status)")
    case 400..<500: .failed(retry: false, why: "status \(status)")
    default: .failed(retry: true, why: "status \(status)")
    }
}

private func readFile(_ url: URL, _ range: (offset: UInt64, len: UInt64)?) -> Outcome {
    do {
        guard let range else { return .bytes(try Data(contentsOf: url, options: .alwaysMapped), tag: nil) }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        try file.seek(toOffset: range.offset)
        return .bytes(try file.read(upToCount: Int(clamping: range.len)) ?? Data(), tag: nil)
    } catch {
        let missing = [.fileNoSuchFile, .fileReadNoSuchFile].contains((error as? CocoaError)?.code)
        return missing ? .missing(why: error.localizedDescription) : .failed(retry: true, why: error.localizedDescription)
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

private struct ImagePixels {
    let source: UIImage
    let width: UInt32
    let height: UInt32
    let pixels: [UInt8]
}

private struct ImageColumns {
    var names = Strings()
    var sizes: [UInt32] = []
    var anchors: [Float] = []
    var margins: [Float] = []
    var widths: [Float] = []
    var pixels: [UInt8] = []

    init() {}

    init?(_ images: [String: PinImage], kept: inout [String: ImagePixels], refused: (String) -> Void) {
        var next: [String: ImagePixels] = [:]
        for (name, image) in images.sorted(by: { $0.key < $1.key }) {
            let held: ImagePixels
            if let same = kept[name], same.source === image.image {
                held = same
            } else if let (width, height, straight) = straightPixels(image.image) {
                held = ImagePixels(source: image.image, width: width, height: height, pixels: straight)
            } else {
                refused("images: \(name) cannot be read")
                return nil
            }
            next[name] = held
            names.append(name)
            sizes += [held.width, held.height]
            anchors += [Float(image.anchorX), Float(image.anchorY)]
            let m = image.margin
            margins += [Float(m.top), Float(m.left), Float(m.bottom), Float(m.right)]
            widths.append(image.size.map { Float($0) } ?? .nan)
            pixels += held.pixels
        }
        kept = next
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
