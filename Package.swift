// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", url: "https://github.com/moyilmaz6/mosaic/releases/download/v0.9.0/MosaicCore-0.9.0.xcframework.zip", checksum: "fa3d178a1cb5dc714f71dc2d234cbb6734cba6379cc4c5586420b9718003be8e"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
