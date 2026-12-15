// swift-tools-version: 6.4
import PackageDescription

let package = Package(
    name: "Mosaic",
    platforms: [.iOS(.v18)],
    products: [.library(name: "Mosaic", targets: ["Mosaic"])],
    targets: [
        .binaryTarget(name: "MosaicCore", url: "https://github.com/moyilmaz6/mosaic/releases/download/v0.5.0/MosaicCore-0.5.0.xcframework.zip", checksum: "66d5005d65be0402c113006a729a21571e38324ed430ca0ab753aca1ff5fc2a1"),
        .target(name: "Mosaic", dependencies: ["MosaicCore"], path: "sdk/swift/Sources/Mosaic"),
    ]
)
