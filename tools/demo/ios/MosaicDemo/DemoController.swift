import Mosaic
import UIKit

final class DemoController: UIViewController {
    private let map = MapView(frame: .zero)
    private let place = UISegmentedControl(items: ["World", "Rome", "Milan", "Florence", "Venice", "Naples"])
    private let daylight = UISegmentedControl(items: ["Day", "Night"])
    private let line = UILabel()
    private let resources = Bundle.main.bundleURL
    private let places = [
        Place(archive: "world.pmtiles", camera: Camera(lon: 12.5, lat: 42, zoom: 1.5, bearing: 0)),
        Place(archive: "rome.pmtiles", camera: Camera(lon: 12.4964, lat: 41.9028, zoom: 13, bearing: 0)),
        Place(archive: "milan.pmtiles", camera: Camera(lon: 9.1900, lat: 45.4642, zoom: 13, bearing: 0)),
        Place(archive: "florence.pmtiles", camera: Camera(lon: 11.2558, lat: 43.7696, zoom: 13, bearing: 0)),
        Place(archive: "venice.pmtiles", camera: Camera(lon: 12.3155, lat: 45.4408, zoom: 13, bearing: 0)),
        Place(archive: "naples.pmtiles", camera: Camera(lon: 14.2681, lat: 40.8518, zoom: 13, bearing: 0)),
    ]
    private var pictureScale = 1
    private var venuesLoaded = false
    private var last = ""
    private var logged = false
    private var measure: Measure?
    private var glows = 0

    override func loadView() {
        view = map
        place.addTarget(self, action: #selector(placeChanged), for: .valueChanged)
        daylight.selectedSegmentIndex = 0
        daylight.addTarget(self, action: #selector(daylightChanged), for: .valueChanged)
        line.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        line.textColor = .white
        line.backgroundColor = UIColor(white: 0, alpha: 0.6)
        line.lineBreakMode = .byTruncatingTail
        let switches = UIStackView(arrangedSubviews: [place, daylight])
        switches.axis = .vertical
        switches.spacing = 8
        for control in [place, daylight] {
            control.backgroundColor = UIColor(white: 1, alpha: 0.85)
        }
        for subview in [switches, line] as [UIView] {
            subview.translatesAutoresizingMaskIntoConstraints = false
            map.addSubview(subview)
        }
        let guide = map.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            switches.topAnchor.constraint(equalTo: guide.topAnchor, constant: 8),
            switches.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 16),
            switches.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -16),
            line.bottomAnchor.constraint(equalTo: guide.bottomAnchor, constant: -8),
            line.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 16),
            line.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -16),
        ])
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        let look =
            argument("-look").flatMap { URL(string: $0, relativeTo: resources)?.absoluteURL }
            ?? resources.appendingPathComponent("look", isDirectory: true)
        map.placedShadowsFrom = argument("-placed-shadows-from").flatMap { Double($0) }
        if let limit = argument("-raised-triangle-limit").flatMap({ Int($0) }) { map.raisedTriangleLimit = limit }
        glows = argument("-glows").flatMap { Int($0) } ?? 0
        if let only = argument("-measure") {
            map.subviews.forEach { $0.isHidden = true }
            measure = Measure(map: map, resources: resources, look: look, only: only, glows: glows)
            return
        }
        map.pinsFromZoom = 4
        map.onPinTap = { [weak self] id in self?.show("pin \(id)") }
        map.onMapTap = { [weak self] lon, lat in self?.show(String(format: "map %.5f, %.5f", lon, lat)) }
        map.onCameraMove = { [weak self] move in
            let camera = move.camera
            self?.log(
                String(
                    format: "camera %.5f,%.5f,%.2f,%.1f,%.1f", camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt))
        }
        map.onReport = { [weak self] kind, message in self?.show("report \(kind) \(message)") }
        map.onPictureWanted = { [weak self] name in
            self?.log("picture wanted \(name)")
            self?.answer(name)
        }

        let tiles = argument("-tiles").flatMap { URL(string: $0, relativeTo: resources) }
        let chosen = tiles.map { url in places.firstIndex { $0.archive == url.lastPathComponent } ?? 0 } ?? 0
        place.selectedSegmentIndex = chosen
        map.languages = argument("-languages").map(languages(from:)) ?? Locale.preferredLanguages
        map.ground = UIColor(red: 60 / 255, green: 74 / 255, blue: 95 / 255, alpha: 1)
        map.look = look
        map.tiles = tiles?.absoluteURL ?? resources.appendingPathComponent(places[chosen].archive)
        map.camera = argument("-camera").flatMap(camera(from:)) ?? places[chosen].camera
        map.glows = scattered(glows, around: map.camera)
    }

    override func viewIsAppearing(_ animated: Bool) {
        super.viewIsAppearing(animated)
        guard measure == nil, !venuesLoaded else { return }
        venuesLoaded = true
        pictureScale = min(3, max(1, Int(traitCollection.displayScale.rounded())))
        loadVenues()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        measure?.start()
    }

    @objc private func placeChanged() {
        let chosen = places[place.selectedSegmentIndex]
        map.tiles = resources.appendingPathComponent(chosen.archive)
        map.camera = chosen.camera
        map.glows = scattered(glows, around: chosen.camera)
    }

    @objc private func daylightChanged() {
        map.light = daylight.selectedSegmentIndex == 0 ? 1 : 0
        map.glows = map.glows.enumerated().map { i, glow in
            var glow = glow
            glow.brightness = map.light == 0 || i % 3 == 0 ? 1 : 0.2
            return glow
        }
    }

    private func loadVenues() {
        let folder = resources.appendingPathComponent("venues", isDirectory: true)
        let venues: Venues
        do {
            venues = try JSONDecoder().decode(Venues.self, from: Data(contentsOf: folder.appendingPathComponent("venues.json")))
        } catch {
            return show("report venues: \(error.localizedDescription)")
        }
        var images: [String: PinImage] = [:]
        for (name, entry) in venues.images {
            guard let image = picture(folder.appendingPathComponent("images/\(name)@\(pictureScale)x.png")),
                entry.anchor.count == 2
            else {
                show("report venues: image \(name) is missing")
                continue
            }
            images[name] = PinImage(image: image, anchorX: entry.anchor[0], anchorY: entry.anchor[1])
        }
        map.images = images
        map.bubble = Bubble(image: venues.bubble.image, digits: venues.bubble.digits)
        map.pins = venues.pins.map {
            Pin(
                id: $0.id, lon: $0.lon, lat: $0.lat, image: $0.image, picture: $0.picture, title: $0.title,
                importance: $0.importance)
        }
    }

    private func answer(_ name: String) {
        let url = resources.appendingPathComponent("venues/pictures/\(name)@\(pictureScale)x.png")
        guard let image = picture(url) else { return }
        guard name.hasSuffix("-slow") else { return map.setPicture(name, image) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
            self?.map.setPicture(name, image)
        }
    }

    private func argument(_ name: String) -> String? {
        let arguments = ProcessInfo.processInfo.arguments
        guard let at = arguments.firstIndex(of: name), at + 1 < arguments.count else { return nil }
        return arguments[at + 1]
    }

    private func picture(_ url: URL) -> UIImage? {
        UIImage(contentsOfFile: url.path)
    }

    private func languages(from text: String) -> [String] {
        text.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    private func camera(from text: String) -> Camera? {
        let parts = text.split(separator: ",").compactMap { Double($0.trimmingCharacters(in: .whitespaces)) }
        guard parts.count == 4 || parts.count == 5 else { return nil }
        return Camera(
            lon: parts[0], lat: parts[1], zoom: parts[2], bearing: parts[3], tilt: parts.count == 5 ? parts[4] : 0)
    }

    private func show(_ text: String) {
        last = text
        log(text)
    }

    private func log(_ text: String) {
        let backend = map.backend
        if !logged, !backend.isEmpty {
            logged = true
            print("mosaic.demo: backend \(backend)")
        }
        line.text = " " + (last.isEmpty ? backend : "\(backend) · \(last)")
        print("mosaic.demo: \(text)")
    }
}

// Spread over about a phone's screen at the camera, closer together in the middle.
func scattered(_ count: Int, around camera: Camera) -> [Glow] {
    let colours = [
        UIColor(red: 1, green: 0.62, blue: 0.25, alpha: 1), UIColor(red: 1, green: 0.35, blue: 0.45, alpha: 1),
        UIColor(red: 0.4, green: 0.65, blue: 1, alpha: 1), UIColor(red: 1, green: 0.85, blue: 0.55, alpha: 1),
    ]
    let point = 360 / (512 * exp2(camera.zoom))
    let part = { (i: Int, step: Double) in (Double(i) * step).truncatingRemainder(dividingBy: 1) }
    return (0..<count).map { i in
        let out = pow(part(i, 0.7548776662466927), 0.7) * point
        let turn = part(i, 0.5698402909980532) * 2 * .pi
        return Glow(
            id: "\(i)", lon: camera.lon + out * cos(turn) * 190,
            lat: min(max(camera.lat + out * sin(turn) * 400 * cos(camera.lat * .pi / 180), -85), 85),
            colour: colours[Int(part(i * i, 0.618) * 4)], size: 5 + Double(i * 7 % 9))
    }
}

private struct Place {
    let archive: String
    let camera: Camera
}

private struct Venues: Decodable {
    struct Entry: Decodable {
        let anchor: [Double]
    }

    struct BubbleEntry: Decodable {
        let image: String
        let digits: [String]
    }

    struct PinEntry: Decodable {
        let id: String
        let lon: Double
        let lat: Double
        let image: String
        let picture: String?
        let title: String?
        let importance: Double
    }

    let images: [String: Entry]
    let bubble: BubbleEntry
    let pins: [PinEntry]
}
