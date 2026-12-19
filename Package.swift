// swift-tools-version: 5.9
import PackageDescription

let releaseVersion = "0.1.9"
let releaseChecksum = "45a8c546f6c7902f1e6a69203f8fc77d8d06c9e71f257c20a23e56c45ff46715"

let package = Package(
    name: "helix-rootshell",
    platforms: [
        .iOS("18.0"),
        .macCatalyst("18.0"),
        .visionOS("26.0"),
    ],
    products: [
        .library(name: "HelixKit", targets: ["HelixKit"]),
    ],
    targets: [
        .binaryTarget(
            name: "HelixKit",
            url: "https://github.com/kitknox/helix-rootshell/releases/download/v\(releaseVersion)/HelixKit.xcframework.zip",
            checksum: releaseChecksum
        ),
    ]
)
