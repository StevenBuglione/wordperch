import AVFAudio
import MentraBluetoothSDK
import UIKit

@MainActor
final class DeviceVoice {
    enum Cue {
        case ready, processing

        var frequencies: [Double] {
            switch self {
            case .ready: return [660, 880]
            case .processing: return [520]
            }
        }
    }

    private let base = URL(string:"https://library.wordperch.internal/wordperch/")!
    private var accessKey = ""
    private var player: AVAudioPlayer?
    private var streaming: MentraBluetoothSDK.PerchSpeechPlayer?
    private var warm: Task<String?,Never>?
    private var recognition: Task<String?,Never>?
    private var microphone: AsyncStream<Data>.Continuation?
    private var micBuffer = Data()
    private var audioActive = false
    private var captureEndedAt: ContinuousClock.Instant?
    private(set) var speechEndedAt: ContinuousClock.Instant?
    private var playback = UUID()
    var onStatus: ((String) -> Void)?

    func configure(url: String, key: String) {
        guard url.trimmingCharacters(in:CharacterSet(charactersIn:"/")) == String(base.absoluteString.dropLast()) else { return }
        accessKey = key
    }

    private func makeRequest(_ path: String, body: Data?, type: String = "application/json") -> URLRequest {
        var request = URLRequest(url:base.appendingPathComponent(path))
        request.timeoutInterval = 30
        if !accessKey.isEmpty { request.setValue("Bearer " + accessKey, forHTTPHeaderField:"Authorization") }
        if let body {
            request.httpMethod = "POST"
            request.setValue(type, forHTTPHeaderField:"Content-Type")
            request.httpBody = body
        }
        return request
    }

    private func request(_ path: String, body: Data? = nil, type: String = "application/json", offset: Int? = nil) async throws -> Data {
        var request = makeRequest(path,body:body,type:type)
        if let offset { request.setValue(String(offset),forHTTPHeaderField:"X-Audio-Offset") }
        let (data,response) = try await URLSession.shared.data(for:request)
        try Task.checkCancellation()
        guard let http = response as? HTTPURLResponse else { throw error("The Wordperch voice gateway is unavailable.") }
        if offset == nil {
            onStatus?("Voice gateway · " + (path.hasPrefix("assistant/voice-media/") ? "media" : path) + " · HTTP " + String(http.statusCode))
        }
        guard http.statusCode == 200 else {
            let message = (try? JSONSerialization.jsonObject(with:data) as? [String:Any])?["error"] as? String
            throw error(message ?? "The Wordperch voice gateway is unavailable.", code:http.statusCode)
        }
        return data
    }

    private func error(_ text: String, code: Int = 1) -> NSError { NSError(domain:"PerchVoice",code:code,userInfo:[NSLocalizedDescriptionKey:text]) }

    func transcribe(_ pcm: Data) async throws -> String {
        let data = try await request("assistant/transcribe",body:pcm,type:"application/octet-stream")
        let text = (try JSONSerialization.jsonObject(with:data) as? [String:Any])?["text"] as? String
        guard let value = text?.trimmingCharacters(in:.whitespacesAndNewlines), !value.isEmpty else {
            onStatus?("Transcription found no speech")
            throw error("I couldn’t make out your words. Try speaking again.",code:2)
        }
        return value
    }

    func startRecognition(onPartial: @escaping (Bool,Int) -> Void) {
        cancelRecognition()
        captureEndedAt = nil
        let (audio, writer) = AsyncStream<Data>.makeStream(bufferingPolicy:.bufferingOldest(64))
        microphone = writer
        recognition = Task { [weak self] in
            guard let self else { return nil }
            do {
                let started = try await request("assistant/perch-mic",body:Data(#"{}"#.utf8))
                guard let turn = (try JSONSerialization.jsonObject(with:started) as? [String:String])?["turn"],
                      turn.range(of:"^[A-Za-z0-9_-]{43}$",options:.regularExpression) != nil else { return nil }
                let path = "assistant/perch-mic/" + turn
                var offset = 0
                for await packet in audio {
                    try Task.checkCancellation()
                    let result = try await request(path + "/chunk",body:Self.boostMic(packet),type:"application/octet-stream",offset:offset)
                    offset += packet.count
                    let simple = (try JSONSerialization.jsonObject(with:result) as? [String:Bool])?["simple"] == true
                    if offset == packet.count { onStatus?("Mic streaming to gateway") }
                    onPartial(simple,offset)
                }
                try Task.checkCancellation()
                let result = try await request(path + "/finish",body:Data(),type:"application/octet-stream",offset:offset)
                let text = (try JSONSerialization.jsonObject(with:result) as? [String:String])?["text"]?.trimmingCharacters(in:.whitespacesAndNewlines)
                guard let text, !text.isEmpty else { return nil }
                onStatus?("Streaming transcript ready · \(offset / 32) ms audio")
                return text
            } catch { return nil }
        }
    }

    private static func boostMic(_ packet: Data) -> Data {
        var output = packet
        output.withUnsafeMutableBytes { samples in
            for offset in stride(from:0,to:samples.count - 1,by:2) {
                let sample = Int(samples.loadUnaligned(fromByteOffset:offset,as:Int16.self).littleEndian)
                let bits = UInt16(bitPattern:Int16(clamping:sample * 2))
                samples[offset] = UInt8(truncatingIfNeeded:bits)
                samples[offset + 1] = UInt8(bits >> 8)
            }
        }
        return output
    }

    func sendMic(_ chunk: Data) {
        guard let microphone else { return }
        micBuffer.append(chunk)
        if micBuffer.count >= 6400 {
            if case .dropped = microphone.yield(micBuffer) { cancelRecognition() }
            micBuffer = Data()
        }
    }

    func finishRecognition() async -> String? {
        let result = recognition
        if !micBuffer.isEmpty { microphone?.yield(micBuffer) }
        micBuffer = Data()
        microphone?.finish()
        microphone = nil
        return await result?.value
    }

    func markCaptureEnded() { captureEndedAt = .now }

    func cancelRecognition() {
        recognition?.cancel()
        recognition = nil
        microphone?.finish()
        microphone = nil
        micBuffer = Data()
    }

    func stop() {
        stopOutput()
        releaseAudio()
    }

    private func stopOutput() {
        playback = UUID()
        if let streaming {
            self.streaming = nil
            Task { await streaming.stop() }
        }
        if let player {
            player.stop()
            self.player = nil
        }
    }

    private func activateAudio() throws -> AVAudioSession {
        let audio = AVAudioSession.sharedInstance()
        if !audioActive {
            try audio.setCategory(.playback,mode:.default,options:.mixWithOthers)
            try audio.setActive(true)
            audioActive = true
        }
        return audio
    }

    func releaseAudio() {
        guard audioActive, player == nil, streaming == nil else { return }
        try? AVAudioSession.sharedInstance().setActive(false,options:.notifyOthersOnDeactivation)
        audioActive = false
    }

    func warmSpeech() {
        warm?.cancel()
        warm = Task { [weak self] in
            guard let self, let data = try? await self.request("assistant/perch-speech",body:Data(#"{"warm":true}"#.utf8)),
                  let response = try? JSONSerialization.jsonObject(with:data) as? [String:Any] else { return nil }
            if response["reused"] as? Bool == true { onStatus?("GPT voice connection reused") }
            return response["session"] as? String
        }
    }

    private func speakStream(_ text: String, session: String, id: UUID, progress: ((Double) -> Void)?) async throws -> Bool {
        let body = try JSONSerialization.data(withJSONObject:["text":text,"session":session])
        let (bytes,response): (URLSession.AsyncBytes, URLResponse)
        do { (bytes,response) = try await URLSession.shared.bytes(for:makeRequest("assistant/perch-speech",body:body)) }
        catch {
            try throwIfCancelled(id)
            let reason = error as NSError
            onStatus?("GPT stream connection · \(reason.domain) \(reason.code)")
            return false
        }
        guard playback == id else { throw CancellationError() }
        guard let http = response as? HTTPURLResponse else { return false }
        onStatus?("GPT stream response · HTTP \(http.statusCode)")
        guard http.statusCode == 200 else { return false }
        let audio: AVAudioSession
        do {
            audio = try activateAudio()
        } catch {
            onStatus?("GPT stream audio session failed · \((error as NSError).code)")
            return false
        }
        defer {
            if playback == id {
                streaming = nil
            }
        }
        guard let output = try? MentraBluetoothSDK.PerchSpeechPlayer() else {
            onStatus?("GPT stream player could not start")
            return false
        }
        streaming = output
        var totalMs: Double?
        let estimatedMs = max(1300,Double(text.split(whereSeparator:\.isWhitespace).count) * 430)
        let progressTask: Task<Void,Never>? = progress.map { report in
            Task {
                while !Task.isCancelled, playback == id {
                    let played = await output.playedMilliseconds()
                    if played > 0 { report(min(0.98,Double(played) / max(1,totalMs ?? estimatedMs))) }
                    try? await Task.sleep(for:.milliseconds(180))
                }
            }
        }
        defer { progressTask?.cancel() }
        var pcm = Data()
        pcm.reserveCapacity(4800)
        var queued = 0
        do {
            for try await byte in bytes {
                guard playback == id else { throw CancellationError() }
                pcm.append(byte)
                if pcm.count == 4800 {
                    try await output.write(pcm)
                    pcm.removeAll(keepingCapacity:true)
                    queued += 4800
                    if queued == 9600 {
                        let route = audio.currentRoute.outputs.map(\.portName).joined(separator:", ")
                        let elapsed = captureEndedAt.map { start in
                            let duration = start.duration(to:.now).components
                            return " · \(duration.seconds * 1000 + duration.attoseconds / 1_000_000_000_000_000) ms after capture"
                        } ?? ""
                        onStatus?("GPT stream started · " + route + elapsed)
                    }
                }
            }
            if !pcm.count.isMultiple(of:2) { pcm.removeLast() }
            totalMs = Double(queued + pcm.count) / 48
            if !pcm.isEmpty { try await output.write(pcm) }
            let duration = try await output.finish()
            guard playback == id else { throw CancellationError() }
            onStatus?("GPT stream played · \(duration) ms")
            if duration > 0 { speechEndedAt = .now; progress?(1) }
            return duration > 0
        } catch {
            await output.stop()
            let reason = error as NSError
            onStatus?("GPT stream player · \(reason.domain) \(reason.code)")
            if queued >= 9600 { throw error }
            try throwIfCancelled(id)
            return false
        }
    }

    private func throwIfCancelled(_ id: UUID) throws {
        try Task.checkCancellation()
        guard playback == id else { throw CancellationError() }
    }

    private static func cueAudio(_ cue: Cue) -> Data {
        let rate = 24000
        let noteLength = 1320
        let gapLength = 360
        let frequencies = cue.frequencies
        let pcmLength = (frequencies.count * (noteLength + gapLength) - gapLength) * 2
        var data = Data()
        func append<T: FixedWidthInteger>(_ value: T) {
            var bits = value.littleEndian
            withUnsafeBytes(of:&bits) { data.append(contentsOf:$0) }
        }
        data.append(contentsOf:"RIFF".utf8)
        append(UInt32(36 + pcmLength))
        data.append(contentsOf:"WAVEfmt ".utf8)
        append(UInt32(16))
        append(UInt16(1)) // Linear PCM, mono.
        append(UInt16(1))
        append(UInt32(rate))
        append(UInt32(rate * 2))
        append(UInt16(2))
        append(UInt16(16))
        data.append(contentsOf:"data".utf8)
        append(UInt32(pcmLength))
        for (index,frequency) in frequencies.enumerated() {
            if index > 0 { data.append(Data(repeating:0,count:gapLength * 2)) }
            for sample in 0..<noteLength {
                let envelope = min(1,Double(sample) / 120,Double(noteLength - 1 - sample) / 360)
                let phase = 2 * Double.pi * frequency * Double(sample) / Double(rate)
                append(Int16(5800 * envelope * sin(phase)))
            }
        }
        return data
    }

    func playCue(_ cue: Cue) {
        guard player == nil else { return }
        do {
            let sound = try AVAudioPlayer(data:Self.cueAudio(cue))
            let audio = try activateAudio()
            guard sound.play() else { throw error("iOS could not play the voice cue.") }
            player = sound
            let stage = cue == .ready ? "ready" : "processing"
            Task {
                try? await Task.sleep(for:.milliseconds(45))
                guard player === sound else { return }
                if sound.currentTime > 0 {
                    let route = audio.currentRoute.outputs.map(\.portName).joined(separator:", ")
                    onStatus?("Voice cue · " + stage + " · " + route)
                }
                while player === sound && sound.isPlaying { try? await Task.sleep(for:.milliseconds(50)) }
                if player === sound { player = nil }
            }
        } catch {
            let reason = error as NSError
            onStatus?("Voice cue failed · " + reason.domain + " " + String(reason.code))
        }
    }

    func speak(_ text: String, progress: ((Double) -> Void)? = nil) async throws {
        speechEndedAt = nil
        stopOutput()
        let id = playback
        let preparation = warm
        warm = nil
        if let session = await preparation?.value, text.count <= 1080 {
            try throwIfCancelled(id)
            if try await speakStream(text,session:session,id:id,progress:progress) { return }
            onStatus?("GPT streaming unavailable · using audio file")
        }
        let json = try JSONSerialization.data(withJSONObject:["text":String(text.prefix(1200)),"locked":false])
        let result = try await request("assistant/voice-reply",body:json)
        guard let ticket = (try JSONSerialization.jsonObject(with:result) as? [String:Any])?["ticket"] as? String,
              ticket.range(of:"^[A-Za-z0-9_-]{43}$",options:.regularExpression) != nil else { throw error("Invalid voice response.") }
        guard playback == id else { throw CancellationError() }
        let data = try await request("assistant/voice-media/" + ticket)
        guard playback == id else { throw CancellationError() }
        let audio = try activateAudio()
        defer {
            if playback == id {
                player?.stop()
                player = nil
            }
        }
        let sound = try AVAudioPlayer(data:data)
        player = sound
        guard sound.play() else { throw error("iOS could not start audio playback.") }
        var reported = false
        while playback == id, sound.isPlaying {
            try await Task.sleep(for:.milliseconds(120))
            if sound.duration > 0 { progress?(min(1,sound.currentTime / sound.duration)) }
            if !reported, sound.currentTime > 0 {
                let route = audio.currentRoute.outputs.map(\.portName).joined(separator:", ")
                onStatus?("Voice playback · " + route)
                reported = true
            }
        }
        guard playback == id else { throw CancellationError() }
        guard reported else { throw error("Audio output stopped before playback advanced.") }
        progress?(1)
        speechEndedAt = .now
    }
}
