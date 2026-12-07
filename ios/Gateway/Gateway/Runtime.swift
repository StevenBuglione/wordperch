import SwiftUI

@MainActor
struct GatewayModule: Identifiable {
    let id: String
    let name: String
    let icon: String
    let summary: String
    let screen: () -> AnyView
    let enter: () -> Void
    let leave: () -> Void
    let gesture: (String) -> Void
}

@MainActor
final class Tally: ObservableObject {
    @Published private(set) var count = UserDefaults.standard.integer(forKey: "gateway.tally")
    var changed: (() -> Void)?
    func adjust(_ amount: Int) {
        count = max(0, count + amount)
        UserDefaults.standard.set(count, forKey:"gateway.tally")
        changed?()
    }
    var frame: [String: Any] {
        ["word":"\(count)", "status":"Tap to add · Swipe up to subtract", "titles":"Tally"]
    }
}

struct TallyView: View {
    @ObservedObject var tally: Tally
    var body: some View {
        VStack(spacing: 24) {
            Text(tally.count, format:.number).font(.system(size:96, weight:.semibold, design:.rounded))
                .monospacedDigit().contentTransition(.numericText())
                .accessibilityLabel("Tally count").accessibilityValue(String(tally.count))
            HStack(spacing:32) {
                Button { tally.adjust(-1) } label: { Image(systemName:"minus.circle.fill") }
                    .accessibilityLabel("Subtract one").disabled(tally.count == 0)
                Button { tally.adjust(1) } label: { Image(systemName:"plus.circle.fill") }
                    .accessibilityLabel("Add one")
            }.font(.largeTitle)
            Text("On the glasses, tap to add one or swipe up to subtract.").foregroundStyle(.secondary)
                .multilineTextAlignment(.center).padding(.horizontal)
        }.frame(maxWidth:.infinity,maxHeight:.infinity)
    }
}

@MainActor
final class GatewayRuntime: ObservableObject {
    let direct = DirectGlasses()
    let voice = DeviceVoice()
    let link = GlassesLink()
    private var voiceTask: Task<Void,Never>?
    private var voiceID = UUID()
    private var followUps = 0
    let reader = GatewayReader()
    let tally = Tally()
    @Published private(set) var active: String?
    private var firstRevision = 0
    private var selection = 0
    private var attemptedLaunchConnection = false
    private var lastFrame: [String:Any]?
    private var lastParts: [[String:Any]]?
    private var lastMenu: [[String:Any]] = []
    lazy var apps: [GatewayModule] = [
        GatewayModule(id:"wordperch",name:"Wordperch",icon:"book.pages",summary:"Library, notebook and reading assistant",
                      screen:{[unowned self] in AnyView(ReaderView(controller: reader))},
                      enter:{[unowned self] in reader.active = true},
                      leave:{[unowned self] in reader.active = false},
                      gesture:{[unowned self] in reader.signal($0)}),
        GatewayModule(id:"tally",name:"Tally",icon:"plus.forwardslash.minus",summary:"A counter for your ring",
                      screen:{[unowned self] in AnyView(TallyView(tally:tally))},
                      enter:{[unowned self] in present(tally.frame)},leave:{},
                      gesture:{[unowned self] event in
                          if event == "tap" || event == "down" { tally.adjust(1) }
                          if event == "up" { tally.adjust(-1) }
                      })
    ]
    var current: GatewayModule? { apps.first { $0.id == active } }
    init() {
        reader.onFrame = { [weak self] frame, parts, menu in
            if self?.active == "wordperch" { self?.present(frame,parts:parts,menu:menu) }
        }
        reader.onPlaybackFrame = { [weak self] frame, parts, menu in
            guard let self, active == "wordperch", direct.ready else { return ["ok":false] }
            lastFrame = frame
            lastParts = parts
            lastMenu = menu
            return await direct.displayPlayback(frame,parts:parts,menu:menu)
        }
        reader.onHome = { [weak self] in self?.select(nil) }
        reader.onCapture = { [weak self] mode in
            guard let self, active == "wordperch" else { return }
            guard direct.ready else {
                Task { [weak self] in try? await self?.reader.finishCapture(mode,Data()) }
                return
            }
            guard !direct.recording else { return }
            voiceTask?.cancel()
            voiceID = UUID()
            followUps = 0
            voice.stop()
            voice.cancelRecognition()
            if mode == "assistant" { prepareVoiceTurn() }
            direct.beginRecording(mode:mode,showPrompt:false)
        }
        tally.changed = { [weak self] in
            if let self, active == "tally" { present(tally.frame) }
        }
        link.refresh = { [weak self] in
            guard let self, !direct.engaged else { return }
            firstRevision = link.revision + 1
            if let lastFrame { present(lastFrame,parts:lastParts,menu:lastMenu) } else { homeFrame() }
        }
        link.input = { [weak self] gesture, revision in
            guard let self, !direct.engaged, revision >= firstRevision else { return }
            handle(gesture)
        }
        reader.voice = voice
        reader.onVoiceIssue = { [weak self] error in
            self?.direct.trace("Native voice playback failed · \(error.domain) \(error.code)")
        }
        voice.onStatus = { [weak self] message in self?.direct.trace(message) }
        direct.onStart = { [weak self] in
            self?.reader.direct = true
            if self?.link.running == true { self?.link.stop() }
        }
        direct.onReady = { [weak self] in
            guard let self else { return }
            direct.setReaderPresentation(active == "wordperch")
            if let lastFrame { present(lastFrame,parts:lastParts,menu:lastMenu) } else { homeFrame() }
        }
        direct.onGesture = { [weak self] action in
            guard let self else { return }
            if active == "wordperch" {
                current?.gesture(action)
                return
            }
            if action == "hold" { startVoice(); return }
            if action == "double" { select(nil); return }
            handle(action)
        }
        direct.onMicReady = { [weak self] mode in
            guard let self, mode == "assistant" else { return }
            if active == "wordperch" { reader.voiceStatus("listening") }
            if !direct.waitingForFollowUp { voice.playCue(.ready) }
        }
        direct.onFollowUpEnded = { [weak self] in
            guard let self else { return }
            voice.cancelRecognition()
            reader.signal("follow-up-ended")
        }
        direct.onClip = { [weak self] audio, mode in self?.heard(audio,mode:mode) }
        direct.onMicChunk = { [weak self] chunk in self?.voice.sendMic(chunk) }
        direct.onStop = { [weak self] in
            guard let self else { return }
            endVoice()
            if active == "wordperch" && reader.direct { reader.signal("cancel-capture") }
        }
    }
    private func handle(_ gesture: String) {
        if gesture == "home" { select(nil); return }
        if let current { current.gesture(gesture); return }
        switch gesture {
        case "up": selection = max(0,selection - 1); homeFrame()
        case "down": selection = min(apps.count - 1,selection + 1); homeFrame()
        case "tap": select(apps[selection].id)
        default: break
        }
    }
    func reconnectOnLaunch() {
        guard !attemptedLaunchConnection else { return }
        attemptedLaunchConnection = true
        if direct.shouldReconnectOnLaunch { direct.reconnect() }
    }
    func startCompanion() {
        direct.stop()
        reader.direct = false
        link.start()
    }
    func startVoice() {
        guard direct.ready else { return }
        endVoice()
        prepareVoiceTurn()
        direct.beginRecording()
    }
    private func prepareVoiceTurn() {
        voice.warmSpeech()
        voice.startRecognition { [weak self] simple,offset in
            self?.direct.updateVoiceEndpoint(simple:simple,offset:offset)
        }
    }
    private func endVoice() {
        followUps = 0
        voiceID = UUID()
        voiceTask?.cancel()
        voiceTask = nil
        voice.stop()
        voice.cancelRecognition()
        direct.cancelRecording()
    }
    private func heard(_ audio: Data, mode: String) {
        let id = voiceID
        let module = active
        if mode == "assistant" { voice.markCaptureEnded() }
        direct.trace("Clip received · " + String(audio.count / 32) + " ms")
        if module != "wordperch" { direct.send("Processing voice request…") }
        let lease = UIApplication.shared.beginBackgroundTask(withName:"Wordperch voice request") { [weak self] in
            Task { @MainActor in if self?.voiceID == id { self?.endVoice() } }
        }
        if mode == "assistant", !audio.isEmpty { voice.playCue(.processing) }
        voiceTask = Task {
            defer {
                if voiceID == id { voice.releaseAudio() }
                if lease != .invalid { UIApplication.shared.endBackgroundTask(lease) }
            }
            do {
                if module == "wordperch" {
                    try await reader.finishCapture(mode,mode == "assistant" ? Data() : audio,hasSamples:!audio.isEmpty)
                    if mode != "assistant" || audio.isEmpty {
                        if mode == "assistant" { voice.cancelRecognition() }
                        return
                    }
                }
                guard !audio.isEmpty else { return }
                let text: String
                if mode == "assistant", let streamed = await voice.finishRecognition() {
                    text = streamed
                } else {
                    try Task.checkCancellation()
                    text = try await voice.transcribe(audio)
                }
                guard id == voiceID, module == active else { return }
                direct.trace("Gateway transcribed request")
                if module == "wordperch" {
                    try await reader.hear(text)
                    direct.trace("Reader handled voice turn")
                    if let speechEnd = voice.speechEndedAt, speechEnd.duration(to:.now) < .milliseconds(160) {
                        // Let the AirPods output drain before re-enabling the glasses microphone.
                        try await Task.sleep(for:.milliseconds(160))
                    }
                    if voiceID == id, followUps < 3, direct.ready, !direct.recording, await reader.prepareFollowUp() {
                        guard voiceID == id, active == "wordperch", direct.ready, !direct.recording else { return }
                        followUps += 1
                        prepareVoiceTurn()
                        direct.beginRecording(mode:"assistant",showPrompt:false,followUp:true)
                    }
                } else {
                    let reply = "I heard " + text
                    direct.send(reply)
                    try await voice.speak(reply)
                    if id == voiceID { if let lastFrame { present(lastFrame,parts:lastParts,menu:lastMenu) } else { homeFrame() } }
                }
            } catch {
                if voiceID == id {
                    let reason = error as NSError
                    direct.trace("Voice request failed · " + reason.domain + " " + String(reason.code))
                    if module == "wordperch" { reader.voiceStatus(error.localizedDescription) }
                    else { direct.send("Voice request stopped\n" + error.localizedDescription) }
                }
            }
        }
    }
    func select(_ id: String?) {
        guard active != id else { return }
        endVoice()
        current?.leave()
        active = id
        direct.setReaderPresentation(id == "wordperch")
        firstRevision = link.revision + 1
        lastFrame = nil
        lastParts = nil
        lastMenu = []
        if let current {
            present(["word":current.name,"status":"Opening"])
            current.enter()
        } else { homeFrame() }
    }
    private func homeFrame() {
        present(["word":"Your apps","status":"Swipe to choose · Tap to open",
                 "design":["kind":"menu","scope":"Perch Gateway","title":"Your apps",
                           "options":apps.map { ["label":$0.name] },"selection":selection,"foot":"Swipe to choose · Tap to open"]])
    }
    private func present(_ frame: [String:Any], parts: [[String:Any]]? = nil, menu: [[String:Any]] = []) {
        lastFrame = frame
        lastParts = parts
        lastMenu = menu
        if direct.engaged { direct.display(frame,parts:parts,menu:menu) } else { link.display(frame) }
    }
}
