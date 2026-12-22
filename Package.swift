// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", url: "https://github.com/moyilmaz6/mosaic/releases/download/v0.10.1/MosaicCore-0.10.1.xcframework.zip", checksum: "59e52ba12614bfa3b0b4473c4fe3997d096a09e72b3aa21848a001c4451fc42b"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
