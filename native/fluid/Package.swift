// swift-tools-version: 6.0
import PackageDescription

// The engine behind FluidVoice's own model formats, as a library with a C
// interface for crates/worker-fluid. FluidAudio is Apache-2.0 and its Cohere
// kernels are MIT; nothing here comes from FluidVoice itself, which is GPL.
let package = Package(
    name: "MDFluid",
    platforms: [.macOS(.v14)],
    products: [.library(name: "MDFluid", type: .static, targets: ["MDFluid"])],
    dependencies: [
        .package(
            url: "https://github.com/altic-dev/FluidAudio.git",
            revision: "36b301ce3cb0052079e0d7c4f809713d4e7eb956")
    ],
    targets: [
        .target(
            name: "MDFluid",
            dependencies: [.product(name: "FluidAudio", package: "FluidAudio")],
            swiftSettings: [.swiftLanguageMode(.v5)])
    ]
)
