// swift-tools-version: 6.2
import PackageDescription

let package = Package(
  name: "RelayKit",
  defaultLocalization: "fr",
  platforms: [.iOS("26.1"), .macOS("26.0"), .watchOS("26.0")],
  products: [.library(name: "RelayKit", targets: ["RelayKit"])],
  targets: [
    .target(name: "RelayKit", swiftSettings: [.enableUpcomingFeature("NonisolatedNonsendingByDefault")]),
    .testTarget(name: "RelayKitTests", dependencies: ["RelayKit"]),
  ]
)
