// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", url: "https://github.com/moyilmaz6/mosaic/releases/download/v0.7.0/MosaicCore-0.7.0.xcframework.zip", checksum: "d4ddc5e6c6364f957dc6eeb566bd2e5fcf8f46bf5489e1ae33084b924c8be963"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
