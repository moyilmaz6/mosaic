// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", url: "https://github.com/moyilmaz6/mosaic/releases/download/v0.12.2/MosaicCore-0.12.2.xcframework.zip", checksum: "dd78bdcb522f050c8690a78f19cc574661b6d58e42bc6006d8b69f6cc111b300"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
