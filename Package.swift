// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", path: "sdk/swift/MosaicCore.xcframework"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
