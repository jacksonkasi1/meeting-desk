import CoreML
import Foundation

// One model per process and one call at a time, as the worker promises. Each
// function returns 0, or what went wrong: 1 this Mac, 2 the model, 3 the task,
// 4 cancelled. Text is returned in memory the caller wipes and frees.

nonisolated(unsafe) private var loaded: (any Loaded)?
nonisolated(unsafe) private var running: Task<Void, Never>?
private let lock = NSLock()

private final class Box<T>: @unchecked Sendable {
    var result: Result<T, any Error> = .failure(CancellationError())
}

private func wait<T>(_ work: @escaping @Sendable () async throws -> T) throws -> T {
    let box = Box<T>()
    let done = DispatchSemaphore(value: 0)
    let task = Task.detached(priority: .userInitiated) {
        do { box.result = .success(try await work()) } catch { box.result = .failure(error) }
        done.signal()
    }
    lock.withLock { running = task }
    done.wait()
    lock.withLock { running = nil }
    return try box.result.get()
}

private func code(_ error: any Error) -> Int32 {
    switch error {
    case Failure.mac: 1
    case Failure.unsupported: 3
    case is CancellationError: 4
    default: 2
    }
}

private func answer(_ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>, _ work: () throws -> some Encodable)
    -> Int32
{
    do {
        var data = try JSONEncoder().encode(try work())
        defer { data.resetBytes(in: 0..<data.count) }
        let copy = malloc(data.count + 1)!.bindMemory(to: CChar.self, capacity: data.count + 1)
        data.withUnsafeBytes { bytes in
            copy.withMemoryRebound(to: UInt8.self, capacity: data.count) {
                $0.update(from: bytes.bindMemory(to: UInt8.self).baseAddress!, count: data.count)
            }
        }
        copy[data.count] = 0
        out.pointee = copy
        return 0
    } catch {
        return code(error)
    }
}

private func model() throws -> any Loaded {
    guard let loaded else { throw Failure.model }
    return loaded
}

@_cdecl("md_fluid_load")
public func mdFluidLoad(_ kind: UnsafePointer<CChar>, _ folder: UnsafePointer<CChar>) -> Int32 {
    let kind = String(cString: kind)
    let folder = URL(fileURLWithPath: String(cString: folder), isDirectory: true)
    do {
        loaded = try wait { try await load(kind: kind, folder: folder) }
        return 0
    } catch {
        return code(error)
    }
}

@_cdecl("md_fluid_transcribe")
public func mdFluidTranscribe(
    _ samples: UnsafePointer<Float>, _ count: Int, _ language: UnsafePointer<CChar>,
    _ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let samples = Array(UnsafeBufferPointer(start: samples, count: count))
    let language = String(cString: language)
    return answer(out) {
        let model = try model()
        return try wait { try await model.transcribe(samples, language: language) }
    }
}

@_cdecl("md_fluid_listen")
public func mdFluidListen(
    _ samples: UnsafePointer<Float>, _ count: Int, _ language: UnsafePointer<CChar>, _ newLine: Bool,
    _ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let samples = Array(UnsafeBufferPointer(start: samples, count: count))
    let language = String(cString: language)
    return answer(out) {
        let model = try model()
        return try wait { try await model.listen(samples, language: language, newLine: newLine) }
    }
}

@_cdecl("md_fluid_turns")
public func mdFluidTurns(
    _ samples: UnsafePointer<Float>, _ count: Int, _ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let samples = Array(UnsafeBufferPointer(start: samples, count: count))
    return answer(out) {
        let model = try model()
        return try wait { try await model.turns(samples) }
    }
}

@_cdecl("md_fluid_cancel")
public func mdFluidCancel() {
    lock.withLock { running?.cancel() }
}

/// Turns a model package into the form that loads without writing files.
@_cdecl("md_fluid_compile")
public func mdFluidCompile(_ package: UnsafePointer<CChar>, _ target: UnsafePointer<CChar>) -> Int32 {
    let package = URL(fileURLWithPath: String(cString: package))
    let target = URL(fileURLWithPath: String(cString: target))
    do {
        try wait {
            let compiled = try await MLModel.compileModel(at: package)
            defer { try? FileManager.default.removeItem(at: compiled) }
            try FileManager.default.copyItem(at: compiled, to: target)
        }
        return 0
    } catch {
        return code(error)
    }
}
