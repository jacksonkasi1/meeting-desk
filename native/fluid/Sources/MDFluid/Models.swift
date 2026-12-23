import CoreML
import FluidAudio
import Foundation

struct Word: Encodable {
    let text: String
    let start: Double
    let end: Double
    let sure: Float
}

struct Said: Encodable {
    var text = ""
    var words: [Word] = []
}

struct Turn: Encodable {
    let speaker: Int
    let start: Float
    let end: Float
}

enum Failure: Error {
    /// The model needs a newer Mac or a newer macOS.
    case mac
    case model
    case unsupported
}

/// One loaded model. Every kind answers only what it can.
protocol Loaded {
    func transcribe(_ samples: [Float], language: String) async throws -> Said
    /// The whole line so far; nil when the model cannot follow speech.
    func listen(_ samples: [Float], language: String, newLine: Bool) async throws -> String?
    func turns(_ samples: [Float]) async throws -> [Turn]
}

extension Loaded {
    func transcribe(_ samples: [Float], language: String) async throws -> Said { throw Failure.unsupported }
    func listen(_ samples: [Float], language: String, newLine: Bool) async throws -> String? { nil }
    func turns(_ samples: [Float]) async throws -> [Turn] { throw Failure.unsupported }
}

func load(kind: String, folder: URL) async throws -> any Loaded {
    switch kind {
    case "cohere-2":
        guard #available(macOS 26, *), CohereV2Engine.metalIsSupported else { throw Failure.mac }
        return try await Cohere(folder: folder)
    case "nemotron-3-diarization":
        guard #available(macOS 15, *) else { throw Failure.mac }
        return try await Speakers(folder: folder)
    default:
        let versions: [String: AsrModelVersion] = [
            "parakeet-2": .v2, "parakeet-3": .v3, "parakeet-pro": .fluidParakeetPro,
            "parakeet-mini": .fluidParakeetMini, "parakeet-pico": .fluidParakeetPico,
        ]
        guard let version = versions[kind] else { throw Failure.unsupported }
        guard #available(macOS 15, *) else { throw Failure.mac }
        return try await Parakeet(folder: folder, version: version)
    }
}

/// Never the Neural Engine: it needs one to three minutes to prepare a model,
/// and a confined process cannot keep the result.
private func on(_ units: MLComputeUnits) -> MLModelConfiguration {
    let configuration = MLModelConfiguration()
    configuration.computeUnits = units
    return configuration
}

@available(macOS 15, *)
struct Cohere: Loaded {
    /// How much new sound makes it write again.
    private static let step = 0.3
    private let manager = CohereV2AsrManager()

    init(folder: URL) async throws {
        try await manager.loadModels(from: folder, engine: .metal, timing: true)
    }

    func transcribe(_ samples: [Float], language: String) async throws -> Said {
        let found = try await manager.transcribe(audioSamples: samples, language: language)
        return Said(
            text: found.text, words: found.words.map { Word(text: $0.text, start: $0.start, end: $0.end, sure: 1) })
    }

    func listen(_ samples: [Float], language: String, newLine: Bool) async throws -> String? {
        if newLine {
            await manager.cancelStream()
            try await manager.startStream(language: language, partialIntervalSeconds: Self.step)
        }
        // Nil while there is too little new sound; the text has not changed.
        return try await manager.appendStream(samples)?.text ?? Self.same
    }

    /// Tells the caller to keep the text it has.
    static let same = "\u{0}"
}

@available(macOS 15, *)
struct Parakeet: Loaded {
    private let manager: AsrManager

    init(folder: URL, version: AsrModelVersion) async throws {
        // As quick as the GPU here, which needs up to 19 s to load one of them.
        let models = try await AsrModels.loadLocalOnly(
            from: folder, version: version, configuration: on(.cpuOnly))
        manager = AsrManager(config: .default)
        try await manager.initialize(models: models)
    }

    func transcribe(_ samples: [Float], language: String) async throws -> Said {
        // Shorter sound is refused; silence after it changes nothing.
        let shortest = 16_000
        let padded = samples + [Float](repeating: 0, count: max(0, shortest - samples.count))
        let found = try await manager.transcribe(padded, source: .system)
        var words: [Word] = []
        for piece in found.tokenTimings ?? [] {
            let token = piece.token.replacingOccurrences(of: "\u{2581}", with: " ")
            if let last = words.last, !token.hasPrefix(" ") {
                words[words.count - 1] = Word(
                    text: last.text + token, start: last.start, end: piece.endTime, sure: min(last.sure, piece.confidence))
            } else {
                words.append(
                    Word(
                        text: token.trimmingCharacters(in: .whitespaces), start: piece.startTime, end: piece.endTime,
                        sure: piece.confidence))
            }
        }
        return Said(text: found.text, words: words.filter { !$0.text.isEmpty })
    }
}

@available(macOS 15, *)
struct Speakers: Loaded {
    private let diarizer: SortformerDiarizer

    init(folder: URL) async throws {
        let silence = try Data(contentsOf: folder.appendingPathComponent("learnable_sil_emb.f32"))
        guard silence.count == 512 * MemoryLayout<Float>.size else { throw Failure.model }
        let embedding = silence.withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
        // Values of NVIDIA's published streaming configuration.
        let config = try SortformerConfig.nemotron(
            spkcacheUpdatePeriod: SortformerConfig.NemotronGeometry.referenceScriptSpkcacheUpdatePeriod,
            spkcacheSilFramesPerSpk: 1, predScoreThreshold: 0.25, learnedSilenceEmbedding: embedding)
        diarizer = SortformerDiarizer(config: config)
        try await diarizer.initialize(mainModelPath: folder.appendingPathComponent("speakers.mlmodelc"), configuration: on(.cpuAndGPU))
    }

    func turns(_ samples: [Float]) async throws -> [Turn] {
        let timeline = try diarizer.processComplete(samples, keepingEnrolledSpeakers: false)
        return timeline.speakers.values.flatMap { $0.finalizedSegments }
            .map { Turn(speaker: $0.speakerIndex, start: $0.startTime, end: $0.endTime) }
            .sorted { ($0.start, $0.end) < ($1.start, $1.end) }
    }
}
