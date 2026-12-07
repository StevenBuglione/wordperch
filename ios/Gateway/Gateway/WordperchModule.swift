import Capacitor
import SwiftUI
import WebKit

// Only the packaged reader can deliver messages to the native host.
@MainActor
final class GatewayReader: CAPBridgeViewController, WKScriptMessageHandler, WKScriptMessageHandlerWithReply {
    weak var voice: DeviceVoice?
    var onVoiceIssue: ((NSError) -> Void)?
    private var speechID: String?
    var onFrame: (([String: Any], [[String:Any]]?, [[String:Any]]) -> Void)?
    var onPlaybackFrame: (([String:Any], [[String:Any]], [[String:Any]]) async -> [String:Any])?
    var onCapture: ((String) -> Void)?
    var onHome: (() -> Void)?
    var direct = false { didSet { if ready && direct != oldValue { signal(direct ? "direct" : "companion") } } }
    var active = false { didSet { if ready && active != oldValue { signal(active ? "start" : "stop") } } }
    private var ready = false

    override func webView(with frame: CGRect, configuration: WKWebViewConfiguration) -> WKWebView {
        configuration.userContentController.add(self, name: "perchGateway")
        configuration.userContentController.addScriptMessageHandler(self, contentWorld:.page, name:"perchVoice")
        configuration.userContentController.addScriptMessageHandler(self, contentWorld:.page, name:"perchPlayback")
        return super.webView(with: frame, configuration: configuration)
    }
    override func capacitorDidLoad() { bridge?.registerPluginInstance(AssistantAudioPlugin()) }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        let origin = message.frameInfo.securityOrigin
        guard message.frameInfo.isMainFrame, origin.protocol == "capacitor", origin.host == "localhost",
              let data = message.body as? [String: Any] else { return }
        if let url = data["voiceGateway"] as? String {
            voice?.configure(url:url,key:data["accessKey"] as? String ?? "")
        } else if data["ready"] as? Bool == true {
            ready = true
            signal(direct ? "direct" : "companion")
            if active { signal("start") }
        } else if active, data["home"] as? Bool == true {
            onHome?()
        } else if active, let mode = data["capture"] as? String, ["assistant","take-note","voice-search"].contains(mode) {
            onCapture?(mode)
        } else if active, let frame = data["frame"] as? [String: Any], frame["word"] is String {
            onFrame?(frame, data["parts"] as? [[String:Any]], data["menu"] as? [[String:Any]] ?? [])
        }
    }
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage,
                               replyHandler: @escaping (Any?, String?) -> Void) {
        let origin = message.frameInfo.securityOrigin
        guard active, message.frameInfo.isMainFrame, origin.protocol == "capacitor", origin.host == "localhost",
              let payload = message.body as? [String:Any] else {
            replyHandler(false,nil); return
        }
        if message.name == "perchPlayback" {
            guard direct else { replyHandler(false,nil); return }
            if let wait = payload["wait"] as? Double, wait.isFinite, (0...1000).contains(wait) {
                Task {
                    try? await Task.sleep(for:.milliseconds(wait))
                    // Re-enter the background WebView from the native clock as the Bluetooth
                    // gesture path does. A promise reply alone may wait for WebKit to resume.
                    if let tick = payload["tick"] as? String, active, direct {
                        webView?.callAsyncJavaScript("window.perchPlaybackTick?.(tick)",
                            arguments:["tick":tick],in:nil,in:.page,completionHandler:nil)
                    }
                    replyHandler(active && direct,nil)
                }
            } else if let frame = payload["frame"] as? [String:Any], frame["playing"] as? Bool == true,
                      let parts = payload["parts"] as? [[String:Any]], let onPlaybackFrame {
                let menu = payload["menu"] as? [[String:Any]] ?? []
                Task { replyHandler(await onPlaybackFrame(frame,parts,menu),nil) }
            } else { replyHandler(false,nil) }
            return
        }
        guard let data = payload as? [String:String], let voice, let id = data["id"] else {
            replyHandler(false,nil); return
        }
        if data["cancel"] == "yes" {
            if speechID == id { speechID = nil; voice.stop() }
            replyHandler(true,nil)
            return
        }
        guard let text = data["text"], !text.isEmpty, text.count <= 4000 else { replyHandler(false,nil); return }
        speechID = id
        Task {
            do {
                try await voice.speak(text) { [weak self] progress in
                    guard let self, active, speechID == id else { return }
                    webView?.callAsyncJavaScript("window.dispatchEvent(new CustomEvent('perch-speech-progress',{detail:{id,ratio}}))",
                        arguments:["id":id,"ratio":progress],in:nil,in:.page,completionHandler:nil)
                }
                replyHandler(true,nil)
            }
            catch {
                if speechID == id { onVoiceIssue?(error as NSError) }
                replyHandler(false,nil)
            }
            if speechID == id { speechID = nil }
        }
    }

    func finishCapture(_ mode: String, _ audio: Data, hasSamples: Bool = false) async throws {
        guard ready, active, let webView else { return }
        _ = try await webView.callAsyncJavaScript("return await window.perchCaptureResult?.(mode, audio, hasSamples)",
                               arguments:["mode":mode, "audio":audio.base64EncodedString(), "hasSamples":hasSamples],in:nil,contentWorld:.page)
    }

    func prepareFollowUp() async -> Bool {
        guard ready, active, let webView else { return false }
        let result = try? await webView.callAsyncJavaScript("return window.perchPrepareFollowUp?.() === true",
                                                           arguments:[:],in:nil,contentWorld:.page)
        return result as? Bool == true
    }

    func voiceStatus(_ status: String) {
        guard ready, active else { return }
        webView?.callAsyncJavaScript("window.perchVoiceStatus?.(status)", arguments:["status":status],
                                    in:nil, in:.page, completionHandler:nil)
    }

    func hear(_ transcript: String) async throws {
        guard ready, active, let webView else { throw NSError(domain:"PerchReader",code:1,userInfo:[NSLocalizedDescriptionKey:"Open Wordperch first."]) }
        let result = try await webView.callAsyncJavaScript("return await window.perchVoiceTurn?.(text)",
                                        arguments:["text":transcript],in:nil,contentWorld:.page)
        if result as? Bool != true { throw NSError(domain:"PerchReader",code:2,userInfo:[NSLocalizedDescriptionKey:"The reader could not start a voice turn."]) }
    }
    func signal(_ command: String) {
        guard ready else { return }
        webView?.callAsyncJavaScript("window.dispatchEvent(new CustomEvent('perch-input',{detail:command}))",
                                    arguments: ["command":command], in:nil, in:.page, completionHandler: nil)
    }
}

struct ReaderView: UIViewControllerRepresentable {
    let controller: GatewayReader
    func makeUIViewController(context: Context) -> GatewayReader { controller }
    func updateUIViewController(_ controller: GatewayReader, context: Context) {}
}
