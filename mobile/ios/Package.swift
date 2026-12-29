// swift-tools-version: 5.10
// FAS-09 — Paquete SwiftUI multiplataforma (iOS 16+ / macOS 13+ para tests rápidos en host).
import PackageDescription

let package = Package(
    name: "VXPMKit",
    defaultLocalization: "es-CU",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    products: [
        .library(
            name: "VXPMKit",
            targets: ["VXPMKit"]
        )
    ],
    targets: [
        .target(
            name: "VXPMKit",
            path: "Sources/VXPMKit",
            resources: [
                .process("Resources")
            ]
        ),
        .testTarget(
            name: "VXPMKitTests",
            dependencies: ["VXPMKit"],
            path: "Tests/VXPMKitTests"
        )
    ]
)
