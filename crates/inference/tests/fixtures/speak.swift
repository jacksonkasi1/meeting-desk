// Speaks the clips in speech.json with macOS voices. For each clip it writes
// <id>.pcm (16 kHz mono, 16-bit) and <id>.json with the true start of every
// word, taken from the synthesiser's own markers.
//
// The audio is generated on demand and not committed: Apple's licence does not
// cover redistributing it.
//
// usage: speak speech.json output-folder

import AVFoundation

struct Clip: Codable { let id, voice, language, text: String }
struct Mark: Codable { let word: String; let startMs: Int }

final class Speaker {
    let synthesizer = AVSpeechSynthesizer()

    func speak(_ clip: Clip, to folder: URL) {
        guard let voice = AVSpeechSynthesisVoice(identifier: clip.voice) else {
            print("missing voice for \(clip.id)")
            return
        }
        let utterance = AVSpeechUtterance(string: clip.text)
        utterance.voice = voice
        var chunks: [AVAudioPCMBuffer] = []
        var marks: [(NSRange, Int)] = []
        var done = false
        synthesizer.write(utterance, toBufferCallback: { buffer in
            guard let pcm = buffer as? AVAudioPCMBuffer else { return }
            if pcm.frameLength == 0 { done = true } else { chunks.append(pcm) }
        }, toMarkerCallback: { found in
            for m in found where m.mark == .word { marks.append((m.textRange, Int(m.byteSampleOffset))) }
        })
        let limit = Date().addingTimeInterval(60)
        while !done && Date() < limit { RunLoop.current.run(until: Date().addingTimeInterval(0.02)) }
        guard let format = chunks.first?.format else { print("no audio for \(clip.id)"); return }

        let target = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!
        let converter = AVAudioConverter(from: format, to: target)!
        var data = Data()
        var next = 0
        while true {
            let out = AVAudioPCMBuffer(pcmFormat: target, frameCapacity: 16000)!
            let status = converter.convert(to: out, error: nil) { _, state in
                if next < chunks.count { state.pointee = .haveData; next += 1; return chunks[next - 1] }
                state.pointee = .endOfStream
                return nil
            }
            if out.frameLength > 0 {
                data.append(Data(bytes: out.int16ChannelData![0], count: Int(out.frameLength) * 2))
            }
            if status == .endOfStream || status == .error { break }
        }
        let bytesPerFrame = Int(format.streamDescription.pointee.mBytesPerFrame)
        let text = clip.text as NSString
        let words = marks.map { range, offset in
            Mark(word: text.substring(with: range),
                 startMs: Int(Double(offset / bytesPerFrame) / format.sampleRate * 1000))
        }
        try! data.write(to: folder.appendingPathComponent(clip.id + ".pcm"))
        try! JSONEncoder().encode(words).write(to: folder.appendingPathComponent(clip.id + ".json"))
        print("\(clip.id): \(data.count / 32) ms, \(words.count) words")
    }
}

let clips = try! JSONDecoder().decode([Clip].self, from: Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1])))
let folder = URL(fileURLWithPath: CommandLine.arguments[2])
try! FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
let speaker = Speaker()
for clip in clips { speaker.speak(clip, to: folder) }
