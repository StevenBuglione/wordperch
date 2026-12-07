import MentraBluetoothSDK
import SwiftUI

@MainActor
final class DirectGlasses: ObservableObject, MentraBluetoothSDKDelegate {
    @Published private(set) var engaged = false
    @Published private(set) var ready = false
    @Published private(set) var scanning = false
    @Published private(set) var connecting = false
    @Published private(set) var devices: [Device] = []
    @Published private(set) var status = "Disconnected"
    @Published private(set) var discovery = ""
    @Published private(set) var ringStatus = "No ring input yet"
    @Published private(set) var lastGesture = ""
    @Published private(set) var recording = false
    @Published private(set) var sentFirstFrame = false
    @Published private(set) var displayStatus = "Waiting"
    var shouldReconnectOnLaunch: Bool {
        hasSavedGlasses && (UserDefaults.standard.object(forKey:"perch.direct.reconnect") as? Bool ?? true)
    }
    @Published private(set) var hasSavedGlasses = UserDefaults.standard.string(forKey:"perch.g2.name") != nil
    @Published private(set) var events = [String]()
    var onStart: (() -> Void)?
    var onReady: (() -> Void)?
    var onGesture: ((String) -> Void)?
    var onMicReady: ((String) -> Void)?
    var onMicChunk: ((Data) -> Void)?
    var onClip: ((Data, String) -> Void)?
    var onStop: (() -> Void)?

    private lazy var sdk: MentraBluetoothSDK = {
        let instance = MentraBluetoothSDK(configuration: .init(analytics: .disabled))
        instance.delegate = self
        return instance
    }()
    private var scan: ScanSession?
    private var pairDeadline: Task<Void,Never>?
    private var ringDeadline: Task<Void,Never>?
    private var lastScanCount: Int?
    private var g2Stage = "Waiting for both temples"
    private var pairingTrace = [String]()
    private static let traceURL = URL.documentsDirectory.appendingPathComponent("bluetooth-session.log")
    private var scanID = UUID()
    private var session = UUID()
    private var writing: Task<Void,Never>?
    private struct DisplayPart: Equatable {
        let id: String
        let x: Int
        let y: Int
        let w: Int
        let h: Int
        let text: String?
        let image: String?

        init?(values: [String:Any]) {
            guard let id = values["id"] as? String, let x = values["x"] as? Int, let y = values["y"] as? Int,
                  let w = values["w"] as? Int, let h = values["h"] as? Int,
                  (0..<576).contains(x), (0..<288).contains(y),
                  (1...(576-x)).contains(w), (1...(288-y)).contains(h) else { return nil }
            self.id = id
            self.x = x
            self.y = y
            self.w = w
            self.h = h
            text = values["text"] as? String
            image = values["image"] as? String
        }

        var values: [String:Any] {
            var result: [String:Any] = ["id":id, "x":x, "y":y, "w":w, "h":h]
            result["text"] = text
            result["image"] = image
            return result
        }
    }
    private var pending: [DisplayPart]?
    private var pendingReader = false
    private var painted: [String:DisplayPart] = [:]
    private var uncertainWord: String?
    private var preferText = false
    private var currentMenu: [MentraBluetoothSDK.G2PageMenuItem] = []
    private var paintedMenu: [MentraBluetoothSDK.G2PageMenuItem] = []
    private var lastReadableFrame: [String:Any]?
    private var lastScene: Int?
    private var displayRevision = 0
    private var styledSample = (count: 0, started: 0.0, ackTotal: 0, bytes: 0)
    private var previousInput: (String,String,TimeInterval)?
    private var lastRingHold = -Double.infinity
    private var ringSeen = false
    private var clip = Data()
    private var captureMode = "assistant"
    private let followUpWindow = 8
    private var followUp = false
    var waitingForFollowUp: Bool { followUp }
    var onFollowUpEnded: (() -> Void)?
    private var captureBytes = 384000
    private var heardSpeech = false
    private var trailingQuietBytes = 0
    private var simpleCommand = false
    private var clipPeak = 0.0
    private var clipLoudestRMS = 0.0
    private var limit: Task<Void,Never>?
    private var captureLease = UIBackgroundTaskIdentifier.invalid
    private var playbackLease = UIBackgroundTaskIdentifier.invalid
    private var playbackUsingSystem = false
    private var playbackBackgroundExpired = false
    private var playbackReconnect: UUID?

    func log(_ message: String) {
        events.insert(Date.now.formatted(date:.omitted,time:.standard) + "  " + message, at:0)
        if events.count > 12 { events.removeLast() }
    }

    func trace(_ milestone: String) {
        log(milestone)
        pairingTrace.append(ISO8601DateFormatter().string(from:Date.now) + " " + milestone)
        pairingTrace = Array(pairingTrace.suffix(100))
        try? (pairingTrace.joined(separator:"\n") + "\n").write(to:Self.traceURL,atomically:true,encoding:.utf8)
    }

    private func activate() {
        if !engaged {
            engaged = true
            pairingTrace = (try? String(contentsOf:Self.traceURL,encoding:.utf8))?.split(separator:"\n").map(String.init) ?? []
            trace("Direct Bluetooth session started")
            onStart?()
        }
    }

    func find(_ model: DeviceModel, remainingAttempts: Int = 12) {
        guard !connecting, model == .g2 || ready else { return }
        activate()
        cancelScan()
        let id = scanID
        devices = []
        scanning = true
        if remainingAttempts == 12 {
            lastScanCount = nil
            trace(model == .g2 ? "G2 scan requested" : "R1 scan requested")
        }
        discovery = model == .g2 ? "Looking for G2 glasses…" : "Looking for an R1 ring…"
        do {
            scan = try sdk.scan(model:model, timeout:18, onResults:{ [weak self] matches in
                guard let self, scanID == id else { return }
                devices = matches
                if !matches.isEmpty { discovery = "Choose your device" }
                if matches.count != lastScanCount {
                    lastScanCount = matches.count
                    if !matches.isEmpty { trace(model == .g2 ? "G2 found" : "R1 found") }
                }
            }, onDiagnostic:{ [weak self] hint in
                guard let self, scanID == id else { return }
                if hint.code == "device_connected_on_phone" {
                    discovery = "The phone already has a connection. In Even, open My Devices → Connection → Disconnect, then scan again."
                    trace("Scan found a matching device already connected to iOS")
                }
            }, onComplete:{ [weak self] matches in
                guard let self, scanID == id else { return }
                scanning = false
                if matches.isEmpty {
                    trace(model == .g2 ? "G2 scan ended without results" : "R1 scan ended without results")
                    if discovery.hasPrefix("Looking") { discovery = "No devices found. Wake the device and scan again." }
                }
            })
        } catch let error as BluetoothSdkError where error.code == "bluetooth_not_ready" && remainingAttempts > 0 {
            Task {
                try? await Task.sleep(for:.milliseconds(600))
                if scanID == id, engaged { find(model, remainingAttempts:remainingAttempts-1) }
            }
        } catch {
            scanning = false
            discovery = error.localizedDescription
            trace("Bluetooth scan failed: " + ((error as? BluetoothSdkError)?.code ?? "unknown"))
        }
    }

    private func cancelScan() {
        scanID = UUID()
        scan?.stop()
        scan = nil
        scanning = false
    }

    func connect(_ device: Device) {
        guard engaged, !connecting else { return }
        cancelScan()
        devices = []
        discovery = ""
        if device.model == .r1 {
            connectRing(device)
            return
        }
        UserDefaults.standard.set(device.name,forKey:"perch.g2.name")
        UserDefaults.standard.set(device.identifier,forKey:"perch.g2.identifier")
        hasSavedGlasses = true
        UserDefaults.standard.set(true,forKey:"perch.direct.reconnect")
        startGlassesConnection {
            try sdk.connect(to:device)
        }
    }

    private func connectRing(_ device: Device) {
        guard ready else { return }
        do {
            // Keep the R1 manager created by the scan.
            try sdk.connect(to:device,options:.init(cancelExistingConnectionAttempt:false))
            ringSeen = false
            ringStatus = "Connecting · approve the iPhone pairing prompt"
            trace("R1 connection requested")
            ringDeadline?.cancel()
            ringDeadline = Task {
                do { try await Task.sleep(for:.seconds(35)) } catch { return }
                ringStatus = "R1 still waiting · wake it and try again"
                trace("R1 connection deadline exceeded")
            }
        } catch {
            discovery = error.localizedDescription
            trace("R1 connection could not start")
        }
    }

    private func startGlassesConnection(_ start: () throws -> Void) {
        do {
            try start()
            waitForGlasses()
        } catch {
            status = error.localizedDescription
            trace("G2 connection could not start: " + ((error as? BluetoothSdkError)?.code ?? "unknown"))
        }
    }

    private func waitForGlasses() {
        connecting = true
        g2Stage = "Waiting for both temples"
        status = "Connecting to G2…"
        trace("G2 connection requested")
        pairDeadline?.cancel()
        pairDeadline = Task {
            do { try await Task.sleep(for:.seconds(58)) } catch { return }
            connecting = false
            status = "G2 hasn’t finished connecting"
            discovery = "If iOS showed Bluetooth pairing prompts, approve them and choose Reconnect saved G2."
            trace("G2 connection did not become ready · " + g2Stage)
        }
    }

    func reconnect(remainingAttempts: Int = 12) {
        guard !ready, !connecting else { return }
        UserDefaults.standard.set(true,forKey:"perch.direct.reconnect")
        activate()
        cancelScan()
        devices = []
        discovery = ""
        guard let name = UserDefaults.standard.string(forKey:"perch.g2.name") else { return }
        let id = scanID
        if sdk.sdkState.defaultDevice == nil {
            sdk.setDefaultDevice(Device(model:.g2,name:name,identifier:UserDefaults.standard.string(forKey:"perch.g2.identifier")))
        }
        do {
            // A first launch can ask for Bluetooth permission before the central becomes ready.
            try sdk.connectDefault()
        } catch let error as BluetoothSdkError where error.code == "bluetooth_not_ready" && remainingAttempts > 0 {
            status = "Waiting for iPhone Bluetooth…"
            Task {
                try? await Task.sleep(for:.milliseconds(600))
                if scanID == id, engaged { reconnect(remainingAttempts:remainingAttempts-1) }
            }
            return
        } catch {
            status = error.localizedDescription
            trace("G2 reconnect could not start: " + ((error as? BluetoothSdkError)?.code ?? "unknown"))
            return
        }
        waitForGlasses()
    }

    func stop() {
        UserDefaults.standard.set(false,forKey:"perch.direct.reconnect")
        guard engaged else { return }
        engaged = false
        cancelScan()
        pairDeadline?.cancel()
        ringDeadline?.cancel()
        connecting = false
        endPlayback()
        resetOutput()
        cancelRecording()
        sdk.disconnect()
        onStop?()
        ready = false
        devices = []
        discovery = ""
        status = "Disconnected"
        lastGesture = ""
        previousInput = nil
        lastRingHold = -Double.infinity
        ringSeen = false
        ringStatus = "No ring input yet"
        trace("Direct Bluetooth session ended")
    }

    private func resetOutput() {
        if playbackReconnect == nil { endPlayback() }
        session = UUID()
        writing?.cancel()
        writing = nil
        pending = nil
        pendingReader = false
        painted = [:]
        uncertainWord = nil
        paintedMenu = []
        preferText = false
        lastReadableFrame = nil
        lastScene = nil
        styledSample = (0,0,0,0)
        displayRevision += 1
        sentFirstFrame = false
        displayStatus = "Waiting"
    }

    func setReaderPresentation(_ enabled: Bool) {
        if ready { sdk.setG2ReaderPresentation(enabled) }
    }

    private func noteFrame(_ frame: [String:Any], menu: [[String:Any]]) {
        displayRevision += 1
        lastReadableFrame = frame
        let scene = frame["scene"] as? Int
        if scene != lastScene, let scene {
            let state = UIApplication.shared.applicationState == .active ? "foreground" : "background"
            let kind = frame["playing"] as? Bool == true ? "playing" : frame["surface"] as? String ??
                (frame["design"] as? [String:Any])?["kind"] as? String ?? "menu"
            trace("Reader scene \(scene) · \(kind) · iPhone \(state)")
            styledSample = (0,0,0,0)
        }
        lastScene = scene
        currentMenu = menu.prefix(10).compactMap { entry in
            guard let id = entry["id"] as? Int, let number = Int32(exactly:id), number > 0,
                  let label = entry["label"] as? String, (1...31).contains(label.utf8.count) else { return nil }
            return .init(id:number,label:label)
        }
    }

    func display(_ frame: [String:Any], parts: [[String:Any]]? = nil, menu: [[String:Any]] = []) {
        if frame["playing"] as? Bool != true { endPlayback() }
        guard ready else { return }
        noteFrame(frame,menu:menu)
        if !preferText, let parts {
            let reader = (frame["design"] as? [String:Any])?["kind"] as? String == "reader"
            schedule(parts.compactMap(DisplayPart.init(values:)),reader:reader)
        } else {
            send(Self.text(frame))
        }
    }

    func displayPlayback(_ frame: [String:Any], parts: [[String:Any]], menu: [[String:Any]]) async -> [String:Any] {
        let started = ProcessInfo.processInfo.systemUptime
        guard ready, let word = frame["word"] as? String else { return ["ok":false] }
        if playbackLease == .invalid, !playbackBackgroundExpired || UIApplication.shared.applicationState == .active {
            playbackBackgroundExpired = false
            playbackLease = UIApplication.shared.beginBackgroundTask(withName:"Wordperch playback") { [weak self] in
                Task { @MainActor in
                    guard let self else { return }
                    self.trace("iOS ended the reader playback window")
                    self.playbackBackgroundExpired = true
                    self.releasePlaybackLease()
                }
            }
        }
        noteFrame(frame,menu:menu)
        let revision = displayRevision
        let parts = parts.compactMap(DisplayPart.init(values:))
        let fallback = DisplayPart(values:["id":"word","x":0,"y":124,"w":576,"h":40,"text":word])
        let layout = preferText || playbackUsingSystem ?
            parts.filter { $0.id != "wordart" && $0.id != "word" } + [fallback].compactMap { $0 } : parts
        let part = layout.first(where: { $0.id == "wordart" || $0.id == "word" })
        guard let part else { return ["ok":false] }
        if let image = part.image {
            await writing?.value
            guard displayRevision == revision else { return ["ok":false] }
            let menu = currentMenu
            let updated = Dictionary(uniqueKeysWithValues:layout.map { ($0.id,$0) })
            let removed = painted.keys.filter { updated[$0] == nil }
            let details = layout.filter { $0.id != part.id && $0 != painted[$0.id] }
            painted = updated
            paintedMenu = menu
            let result = await sdk.displayG2StyledWord(
                id:part.id,x:part.x,y:part.y,width:part.w,height:part.h,image:image,
                details:details.map(\.values),removing:removed,menu:menu
            )
            let finished = ProcessInfo.processInfo.systemUptime
            let current = displayRevision == revision
            if current {
                if result.ok {
                    uncertainWord = nil
                    if styledSample.count == 0 {
                        styledSample.started = finished
                        trace("Styled playback · \(frame["wordSize"] ?? "?") px · \(result.codec) · first ACK \(result.ackWait) ms · \(result.bytes) bytes")
                    }
                    styledSample.count += 1
                    styledSample.ackTotal += result.ackWait
                    styledSample.bytes += result.bytes
                    let elapsed = finished - styledSample.started
                    if elapsed >= 4 {
                        let intervals = styledSample.count - 1
                        let rate = Int((Double(intervals) * 60 / elapsed).rounded())
                        trace("Styled pace · \(rate) WPM ACKed · \(result.codec) · \(styledSample.ackTotal / styledSample.count) ms mean ACK · \(styledSample.bytes / styledSample.count) bytes/word")
                        styledSample = (1,finished,result.ackWait,result.bytes)
                    }
                } else {
                    uncertainWord = part.id
                    trace("Styled word unacknowledged · \(result.codec) · page \(result.pageWait) ms · ACK \(result.ackWait) ms · \(result.bytes) bytes")
                    if let fallback {
                        playbackUsingSystem = true
                        trace("Styled playback switched to built-in text after image retry")
                        let systemLayout = layout.filter { $0.id != part.id } + [fallback]
                        return await displaySystemWord(fallback, layout:systemLayout, revision:revision,
                                                       started:started, source:"system-recovery")
                    }
                }
            }
            return ["ok":result.ok && current,"nativeMs":Int((finished-started)*1000),
                    "displayWaitMs":result.pageWait,"gattWaitMs":result.writeWait+result.ackWait,
                    "encodeMs":result.encode,"writeMs":result.writeWait,"ackMs":result.ackWait,
                    "imageBytes":result.bytes,"codec":result.codec,
                    "protectedDataAvailable":UIApplication.shared.isProtectedDataAvailable]
        }
        return await displaySystemWord(part, layout:layout, revision:revision, started:started,
                                       source:playbackUsingSystem ? "system-recovery" : "system")
    }

    private func displaySystemWord(_ part: DisplayPart, layout: [DisplayPart], revision: Int,
                                   started: TimeInterval, source: String, canReconnect: Bool = true) async -> [String:Any] {
        schedule(layout,reader:!preferText)
        await writing?.value
        guard displayRevision == revision, painted[part.id] == part else { return ["ok":false] }
        let queuedAt = ProcessInfo.processInfo.systemUptime
        let delivered = await sdk.waitForG2Word(part.id)
        let sentAt = ProcessInfo.processInfo.systemUptime
        var written = false
        if delivered, displayRevision == revision { written = await sdk.waitForG2Writes() }
        let finished = ProcessInfo.processInfo.systemUptime
        if !written, displayRevision == revision || !ready {
            trace("Timed out waiting for playback text")
            if canReconnect, source == "system-recovery" {
                return await reconnectPlayback(part,layout:layout,started:started)
            }
        }
        return ["ok":written && displayRevision == revision,"nativeMs":Int((finished-started)*1000),
                "displayWaitMs":Int((sentAt-queuedAt)*1000),"gattWaitMs":Int((finished-sentAt)*1000),
                "codec":source,"protectedDataAvailable":UIApplication.shared.isProtectedDataAvailable]
    }

    private func reconnectPlayback(_ part: DisplayPart, layout: [DisplayPart], started: TimeInterval) async -> [String:Any] {
        let attempt = UUID()
        playbackReconnect = attempt
        let menu = currentMenu
        trace("Reader reconnecting after the G2 stopped replying")
        sdk.reconnectG2Display()
        let expires = ProcessInfo.processInfo.systemUptime + 9
        while playbackReconnect == attempt, engaged, ProcessInfo.processInfo.systemUptime < expires {
            do { try await Task.sleep(for:.milliseconds(100)) } catch { break }
            guard playbackReconnect == attempt else { break }
            if ready {
                playbackReconnect = nil
                playbackUsingSystem = true
                currentMenu = menu
                trace("Reader reconnected · retrying the same word")
                return await displaySystemWord(part,layout:layout,revision:displayRevision,started:started,
                                               source:"system-recovery",canReconnect:false)
            }
        }
        if playbackReconnect == attempt { endPlayback() }
        return ["ok":false,"codec":"system-recovery"]
    }

    private func endPlayback() {
        playbackReconnect = nil
        playbackUsingSystem = false
        playbackBackgroundExpired = false
        releasePlaybackLease()
    }

    private func releasePlaybackLease() {
        guard playbackLease != .invalid else { return }
        UIApplication.shared.endBackgroundTask(playbackLease)
        playbackLease = .invalid
    }

    static func text(_ frame: [String:Any]) -> String {
        let word = frame["word"] as? String ?? ""
        let design = frame["design"] as? [String:Any] ?? [:]
        if frame["playing"] as? Bool == true || design["kind"] as? String == "playing" { return word }
        var lines = [String]()
        func append(_ text: String?) {
            if let text, !text.isEmpty, !lines.contains(text) { lines.append(text) }
        }
        if design["kind"] as? String == "reader" { append(design["scope"] as? String) }
        append(design["title"] as? String ?? frame["titles"] as? String)
        if let options = design["options"] as? [[String:Any]], !options.isEmpty {
            let selected = min(max(0, design["selection"] as? Int ?? 0), options.count-1)
            let start = min(max(0,selected-1), max(0,options.count-3))
            for index in start..<min(options.count,start+3) {
                if let label = options[index]["label"] as? String { append((index == selected ? "› " : "  ") + label) }
            }
        } else {
            append(design["word"] as? String ?? word)
            append(design["body"] as? String)
            for line in frame["lines"] as? [String] ?? [] { append(line) }
        }
        if design["kind"] as? String == "reader" {
            append(design["meter"] as? String)
            append(design["bookMeter"] as? String)
        }
        append(design["foot"] as? String ?? frame["status"] as? String)
        return String(lines.joined(separator:"\n").prefix(440))
    }

    func send(_ text: String) {
        let values: [String:Any] = ["id":"gateway", "x":24, "y":32, "w":528, "h":224, "text":text]
        if let part = DisplayPart(values:values) { schedule([part]) }
    }

    private func schedule(_ parts: [DisplayPart], reader: Bool = false) {
        guard ready else { return }
        pending = parts
        pendingReader = reader
        guard writing == nil else { return }
        let generation = session
        writing = Task {
            while session == generation, let next = pending, !Task.isCancelled {
                pending = nil
                let reader = pendingReader
                var updated: [String:DisplayPart] = [:]
                for part in next { updated[part.id] = part }
                let changed = next.filter { $0 != painted[$0.id] || $0.id == uncertainWord }
                let removed = painted.keys.filter { id in
                    guard let replacement = updated[id] else { return true }
                    return (painted[id]?.image != nil) != (replacement.image != nil)
                }
                let menu = currentMenu
                guard !changed.isEmpty || !removed.isEmpty || menu != paintedMenu else { continue }
                let accepted = await sdk.displayG2Scene(changed.map(\.values), removing:removed, menu:menu,
                                                        reader:reader)
                guard session == generation else { return }
                if accepted {
                    painted = updated
                    paintedMenu = menu
                    uncertainWord = nil
                    if !sentFirstFrame {
                        sentFirstFrame = true
                        if displayStatus == "Waiting" { displayStatus = "Waiting for G2 display" }
                        trace("First display update submitted")
                    }
                } else {
                    displayStatus = "Display update could not start"
                    trace(displayStatus)
                }
            }
            if session == generation { writing = nil }
        }
    }

    func beginRecording(mode: String = "assistant", showPrompt: Bool = true, followUp: Bool = false) {
        guard ready, !recording else { return }
        captureMode = mode
        self.followUp = followUp
        let seconds = mode == "take-note" ? 25 : mode == "voice-search" ? 6 : followUp ? 20 : 12
        captureBytes = seconds * 32000
        clip = Data()
        heardSpeech = false
        trailingQuietBytes = 0
        simpleCommand = false
        clipPeak = 0
        clipLoudestRMS = 0
        recording = true
        captureLease = UIApplication.shared.beginBackgroundTask(withName:"Glasses microphone") { [weak self] in
            Task { @MainActor in self?.finishRecording() }
        }
        if showPrompt { send("Listening\nTap to send") }
        trace(followUp ? "Jeff follow-up listening · 8 seconds" : "Glasses microphone requested · " + mode)
        sdk.setMicState(enabled:true,useGlassesMic:true)
        limit = Task {
            let firstWindow = followUp ? followUpWindow : seconds
            do {
                try await Task.sleep(for:.seconds(firstWindow))
                if followUp && heardSpeech { try await Task.sleep(for:.seconds(seconds - firstWindow)) }
            } catch { return }
            finishRecording()
        }
    }

    private func endFollowUp() {
        cancelRecording()
        onFollowUpEnded?()
    }

    func finishRecording() {
        guard recording else { return }
        if followUp && !heardSpeech {
            trace("Jeff follow-up ended without speech")
            endFollowUp()
            return
        }
        let mode = captureMode
        var audio = clip
        if mode == "assistant", !audio.isEmpty {
            // Bring quiet glasses speech into the recognizer's range while preserving headroom for loud peaks.
            let gain = max(1,min(10,3000 / max(clipLoudestRMS,1),28000 / max(clipPeak,1)))
            trace("Glasses audio level · peak \(Int(clipPeak)) · speech RMS \(Int(clipLoudestRMS)) · gain \(String(format:"%.1f",gain))")
            if gain > 1 {
                audio.withUnsafeMutableBytes { samples in
                    for offset in stride(from:0,to:samples.count - 1,by:2) {
                        let input = Int16(littleEndian:samples.loadUnaligned(fromByteOffset:offset,as:Int16.self))
                        let output = UInt16(bitPattern:Int16(clamping:Int((Double(input) * gain).rounded())))
                        samples[offset] = UInt8(truncatingIfNeeded:output)
                        samples[offset + 1] = UInt8(output >> 8)
                    }
                }
            }
        }
        let usable = audio.count >= 8000 || mode != "assistant"
        if mode == "assistant", heardSpeech {
            trace("Voice endpoint · \(trailingQuietBytes / 32) ms quiet · \(simpleCommand ? "simple" : "standard")")
        }
        cancelRecording()
        if !usable { trace("No usable glasses audio") }
        onClip?(usable ? audio : Data(), mode)
    }

    func updateVoiceEndpoint(simple: Bool, offset: Int) {
        guard recording, captureMode == "assistant", heardSpeech,
              offset > clip.count - trailingQuietBytes - 3200 else { return }
        simpleCommand = simple
        if simple && trailingQuietBytes >= 14400 { finishRecording() }
    }

    func cancelRecording() {
        guard recording else { return }
        recording = false
        followUp = false
        limit?.cancel()
        limit = nil
        sdk.setMicState(enabled:false)
        clip = Data()
        if captureLease != .invalid { UIApplication.shared.endBackgroundTask(captureLease); captureLease = .invalid }
    }

    func mentraBluetoothSDK(_ sdk: MentraBluetoothSDK, didReceiveMicPcm event: MicPcmEvent) {
        guard recording, sdk.sdkState.currentMic == .glasses, event.encoding == "pcm_s16le",
              event.sampleRate == 16000, event.channels == 1, !event.pcm.isEmpty else { return }
        if clip.isEmpty {
            trace("First G2 microphone sample")
            onMicReady?(captureMode)
        }
        let previousSize = clip.count
        let bytes = event.pcm.prefix(max(0,captureBytes - previousSize))
        clip.append(bytes)
        if captureMode == "assistant" {
            let rms = bytes.withUnsafeBytes { samples -> Double in
                let count = samples.count / 2
                guard count > 0 else { return 0 }
                var total = 0.0
                for offset in stride(from:0,to:count * 2,by:2) {
                    let value = Double(Int16(littleEndian:samples.loadUnaligned(fromByteOffset:offset,as:Int16.self)))
                    clipPeak = max(clipPeak,abs(value))
                    total += value * value
                }
                return (total / Double(count)).squareRoot()
            }
            clipLoudestRMS = max(clipLoudestRMS,rms)
            if followUp && !heardSpeech {
                if rms >= 374 {
                    let remainingSpeech = max(0,previousSize - 8000)
                    captureBytes = min(captureBytes - remainingSpeech, 12 * 32000)
                    // Keep a short lead-in for the first syllable. Idle audio stays on the phone.
                    clip = Data(clip.suffix(from:remainingSpeech))
                    onMicChunk?(clip)
                } else if clip.count >= followUpWindow * 32000 {
                    finishRecording()
                    return
                } else {
                    return
                }
            } else {
                onMicChunk?(Data(bytes))
            }
            if rms >= 374 {
                if trailingQuietBytes > 6400 { simpleCommand = false }
                heardSpeech = true
                trailingQuietBytes = 0
            } else if heardSpeech {
                trailingQuietBytes += bytes.count
            }
        }
        if clip.count == captureBytes || (heardSpeech && trailingQuietBytes >= (simpleCommand ? 14400 : 32000)) { finishRecording() }
    }

    func mentraBluetoothSDK(_ sdk: MentraBluetoothSDK, didUpdateGlasses glasses: GlassesRuntimeState) {
        guard engaged else { return }
        let wasReady = ready
        ready = glasses.ready
        if ready {
            status = ["G2 connected",glasses.device?.firmwareVersion].compactMap { $0 }.joined(separator:" · ")
            if !wasReady {
                connecting = false
                discovery = ""
                pairDeadline?.cancel()
                trace("G2 ready")
                if playbackReconnect == nil { onReady?() }
                else { setReaderPresentation(true) }
            }
        } else if wasReady {
            resetOutput()
            cancelRecording()
            onStop?()
            status = "G2 disconnected"
            trace(status)
        } else if glasses.connected { status = "Preparing G2 display…" }
    }

    func mentraBluetoothSDK(_ sdk: MentraBluetoothSDK, didReceive event: BluetoothEvent) {
        guard engaged, ready else { return }
        if case .raw(let name, let values) = event, name == "perch_context_menu", let id = values["id"] as? Int32 {
            if recording && followUp && !heardSpeech { endFollowUp() }
            if !recording {
                if id == 14 { trace("Talk to assistant selected on glasses") }
                onGesture?("menu:" + String(id))
            }
            return
        }
        guard case .touch(let touch) = event, let raw = touch.gestureName else { return }
        let gestures = ["single_tap":"tap","double_tap":"double","swipe_up":"up","swipe_down":"down","hold":"hold"]
        guard let action = gestures[raw] else { return }
        // R1 notifications can arrive directly or be relayed as a glasses system event.
        let ringRelay = (touch.values["source"] as? NSNumber)?.intValue == 2
        let isRing = touch.deviceModel == DeviceModel.r1.deviceType || ringRelay
        let source = isRing ? "R1" : "G2"
        if isRing && !ringSeen {
            ringSeen = true
            ringDeadline?.cancel()
            ringStatus = "R1 input received"
            trace(ringStatus)
        }
        let now = ProcessInfo.processInfo.systemUptime
        if isRing && action == "hold" {
            guard now - lastRingHold >= 0.55 else { return }
            lastRingHold = now
            trace("R1 long press · " + (ringRelay ? "via G2" : "direct"))
            if recording && !followUp { return }
        }
        if let (prior,device,time) = previousInput, device != source, prior == action, now-time < 0.15 { return }
        previousInput = (action,source,now)
        lastGesture = "\(source) · \(action)"
        if recording {
            if captureMode == "assistant", (action == "up" || action == "down"),
               let design = lastReadableFrame?["design"] as? [String:Any],
               let kind = design["kind"] as? String, kind == "passage" || kind == "reader" ||
               (kind == "text-page" && lastReadableFrame?["surface"] as? String == "assistant") {
                onGesture?(action)
                return
            }
            if followUp && !heardSpeech {
                endFollowUp()
                onGesture?(action)
            } else if action == "tap" || action == "hold" {
                finishRecording()
            }
            return
        }
        onGesture?(action)
    }

    func mentraBluetoothSDK(_ sdk: MentraBluetoothSDK, didLog message: String) {
        guard engaged else { return }
        if message.hasPrefix("G2: Perch microphone") || message.hasPrefix("G2: Perch styled image") {
            trace(message)
            return
        }
        if message.hasPrefix("G2: Perch page needs fallback") {
            guard !preferText, let frame = lastReadableFrame else { return }
            preferText = true
            trace("G2 display rejected the layout · using readable text")
            send(Self.text(frame))
            return
        }
        if message.hasPrefix("G2: Perch page accepted") {
            displayStatus = "Page accepted by glasses"
            trace(message)
            return
        } else if message.hasPrefix("G2: Perch startup sent") || message.hasPrefix("G2: Perch rebuild sent") ||
                    message.hasPrefix("G2: Perch page rejected") || message.hasPrefix("G2: Perch page response timed out") {
            displayStatus = "Waiting for G2 display"
            trace(message)
            return
        }
        if message.hasPrefix("G2: Both sides initialized") {
            g2Stage = "Both temples initialized"
        } else if message.hasPrefix("G2: Connected to") {
            if message.contains("_L_") {
                g2Stage = "Left temple Bluetooth link up"
            } else if message.contains("_R_") {
                g2Stage = "Right temple Bluetooth link up"
            } else {
                g2Stage = "A temple Bluetooth link is up"
            }
        } else if message.hasPrefix("G2: Found NOTIFY char on") {
            g2Stage = message.hasSuffix("LEFT") ? "Left temple Bluetooth service found" : "Right temple Bluetooth service found"
        } else if message.hasPrefix("G2: Authentication response") {
            if message.contains("response: L ") {
                trace("Left temple responded to setup")
            } else if message.contains("response: R ") {
                trace("Right temple responded to setup")
            }
            return
        } else if message.hasPrefix("G2: Sent full Even-compatible init sequence") {
            g2Stage = "Display setup sent to both temples"
        } else if message.hasPrefix("R1: Ring connected") {
            ringDeadline?.cancel()
            ringStatus = ringSeen ? "R1 input received" : "R1 connected · tap to verify"
            trace("R1 initialized")
            return
        } else if message.hasPrefix("R1: Disconnected") || message.hasPrefix("R1: Failed to connect") {
            ringSeen = false
            ringDeadline?.cancel()
            ringStatus = "R1 disconnected"
            trace("R1 disconnected or failed to connect")
            return
        } else if message.hasPrefix("R1: Running init sequence") {
            trace("R1 initializing")
            return
        } else {
            return
        }
        trace(g2Stage)
    }

    func mentraBluetoothSDK(_ sdk: MentraBluetoothSDK, didFail error: BluetoothSdkError) {
        guard engaged else { return }
        switch error.message {
        case "errors:g2ConnectionTimedOut":
            if connecting && !ready { status = "G2 setup timed out · retrying" }
            trace("G2 setup timed out · " + g2Stage)
        case "errors:g2LeftArmUnavailable", "errors:g2RightArmUnavailable":
            let side = error.message.contains("Left") ? "Left" : "Right"
            if connecting && !ready { status = side + " temple unavailable · retrying" }
            trace(side + " temple unavailable")
        default:
            trace("Bluetooth SDK error: " + (error.failureCode ?? error.code))
            discovery = error.localizedDescription
        }
    }
}
