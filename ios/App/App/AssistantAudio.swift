import AVFAudio
import Capacitor
import Security
import UIKit

final class ReaderController: CAPBridgeViewController {
    override func capacitorDidLoad() {
        bridge?.registerPluginInstance(AssistantAudioPlugin())
    }
}

@objc(AssistantAudioPlugin)
final class AssistantAudioPlugin: CAPPlugin, CAPBridgedPlugin {
    let identifier = "AssistantAudioPlugin"
    let jsName = "AssistantAudio"
    let pluginMethods: [CAPPluginMethod] = ["start","stop","status"].compactMap { CAPPluginMethod(name: $0, returnType: CAPPluginReturnPromise) }

    @objc func status(_ call: CAPPluginCall) {
        DispatchQueue.main.async { call.resolve(AssistantAudio.shared.status) }
    }

    @objc func start(_ call: CAPPluginCall) {
        guard let value = call.getString("url"), let url = URL(string: value), url.scheme == "https",
              url.host != nil, url.user == nil, url.password == nil, url.query == nil, url.fragment == nil else {
            call.reject("A private HTTPS gateway is required.")
            return
        }
        DispatchQueue.main.async {
            do {
                try AssistantAudio.shared.start(url)
                call.resolve(AssistantAudio.shared.status)
            } catch { call.reject(error.localizedDescription) }
        }
    }

    @objc func stop(_ call: CAPPluginCall) {
        DispatchQueue.main.async {
            AssistantAudio.shared.stop()
            call.resolve(AssistantAudio.shared.status)
        }
    }
}

// The OS owns the waiting transfer. The app can sleep between real replies.
final class AssistantAudio: NSObject, URLSessionDownloadDelegate, AVAudioPlayerDelegate, @unchecked Sendable {
    static let shared = AssistantAudio()
    static let identifier = "org.wordperch.assistant-replies.1"
    private let key: [String:Any] = [kSecClass as String:kSecClassGenericPassword,
                                    kSecAttrService as String:"org.wordperch.voice", kSecAttrAccount as String:"receiver"]
    private var address: URL?
    private var player: AVAudioPlayer?
    private var playingID: String?
    private var pendingID: String?
    private var task: URLSessionDownloadTask?
    private var retry: DispatchWorkItem?
    private var failures = 0
    private var state = "Off"
    private var completion: (() -> Void)?
    private var verifying = false
    private lazy var background: URLSession = {
        let config = URLSessionConfiguration.background(withIdentifier: Self.identifier)
        config.sessionSendsLaunchEvents = true
        config.isDiscretionary = false
        config.timeoutIntervalForRequest = 240
        config.timeoutIntervalForResource = 300
        return URLSession(configuration: config, delegate: self, delegateQueue: .main)
    }()

    override init() {
        super.init()
        var lookup = key
        lookup[kSecReturnData as String] = true
        var item: CFTypeRef?
        if SecItemCopyMatching(lookup as CFDictionary,&item) == errSecSuccess,
           let data = item as? Data, let value = String(data:data,encoding:.utf8) {
            address = URL(string:value)
            state = "Listening"
        }
        NotificationCenter.default.addObserver(self,selector:#selector(interrupted(_:)),name:AVAudioSession.interruptionNotification,object:nil)
        NotificationCenter.default.addObserver(self,selector:#selector(routeChanged(_:)),name:AVAudioSession.routeChangeNotification,object:nil)
    }
    var status: [String:Any] { ["enabled":address != nil,"state":state,"route":route] }
    private var route: String {
        let outputs = AVAudioSession.sharedInstance().currentRoute.outputs.map(\.portType)
        if outputs.contains(where:{ [.bluetoothA2DP,.bluetoothHFP,.bluetoothLE].contains($0) }) { return "bluetooth" }
        if outputs.contains(.headphones) { return "headphones" }
        if outputs.contains(.builtInSpeaker) { return "speaker" }
        if outputs.contains(.builtInReceiver) { return "receiver" }
        if outputs.contains(.airPlay) { return "airplay" }
        return "other"
    }
    func start(_ url: URL) throws {
        stop()
        var add=key
        add[kSecValueData as String] = Data(url.absoluteString.utf8)
        add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        guard SecItemAdd(add as CFDictionary,nil)==errSecSuccess else { throw URLError(.cannotCreateFile) }
        address=url
        state="Listening"
        failures=0
        listen()
    }

    func restore(completion: (() -> Void)? = nil) {
        if let completion { self.completion=completion }
        let expected=address
        background.getAllTasks { tasks in
            DispatchQueue.main.async {
                guard self.address==expected, let base=expected else { return }
                let existing=tasks.compactMap { $0 as? URLSessionDownloadTask }.first {
                    $0.originalRequest?.url?.deletingLastPathComponent().deletingLastPathComponent().path==base.path && $0.state == .running
                }
                if self.task==nil { self.task=existing }
                if self.task==nil && self.player==nil && !self.verifying { self.listen() }
            }
        }
    }

    func stop() {
        let old=address
        address=nil
        retry?.cancel(); retry=nil
        task?.cancel(); task=nil
        if let id=playingID ?? pendingID, let old { report(old,id,"failed") }
        finishPlayback()
        pendingID=nil
        verifying=false
        state="Off"
        SecItemDelete(key as CFDictionary)
        if let old {
            var request=URLRequest(url:old.appendingPathComponent("stop"))
            request.httpMethod="POST"
            URLSession.shared.dataTask(with:request).resume()
        }
    }

    private func listen() {
        guard let address, task==nil else { return }
        let id=UUID().uuidString.lowercased()
        var request=URLRequest(url:address.appendingPathComponent("next").appendingPathComponent(id))
        request.cachePolicy = .reloadIgnoringLocalCacheData
        let download=background.downloadTask(with:request)
        download.taskDescription=id
        task=download
        download.resume()
    }

    private func report(_ base:URL,_ id:String,_ value:String,then:((String?) -> Void)?=nil) {
        var request=URLRequest(url:base.appendingPathComponent("event"))
        request.httpMethod="POST"
        request.timeoutInterval=5
        request.setValue("application/json",forHTTPHeaderField:"Content-Type")
        request.httpBody=try? JSONSerialization.data(withJSONObject:["request":id,"state":value,"route":route])
        URLSession.shared.dataTask(with:request) { data,_,_ in
            let object=data.flatMap { try? JSONSerialization.jsonObject(with:$0) as? [String:String] }
            DispatchQueue.main.async { then?(object?["state"]) }
        }.resume()
    }

    func urlSession(_ session: URLSession,downloadTask download: URLSessionDownloadTask,didFinishDownloadingTo location:URL) {
        guard let base=address, let url=download.originalRequest?.url,
              url.deletingLastPathComponent().deletingLastPathComponent().path==base.path,
              let response=download.response as? HTTPURLResponse else { return }
        if task?.taskIdentifier==download.taskIdentifier { task=nil }
        if response.statusCode==204 { failures=0; listen(); return }
        if response.statusCode==410 || response.statusCode==403 || response.statusCode==401 {
            stop(); state="Session ended. Start again."; return
        }
        if response.statusCode != 200 || response.mimeType != "audio/wav" { retryLater(); return }
        let id=url.lastPathComponent
        do {
            let bytes=try Data(contentsOf:location)
            guard bytes.count>44,bytes.count <= 5_000_000 else { throw URLError(.cannotDecodeContentData) }
            let next=try AVAudioPlayer(data:bytes)
            failures=0
            verifying=true
            pendingID=id
            let backgroundTime=UIApplication.shared.beginBackgroundTask(expirationHandler:nil)
            report(base,id,"ready") { result in
                defer { if backgroundTime != .invalid { UIApplication.shared.endBackgroundTask(backgroundTime) } }
                guard self.address==base,self.pendingID==id else { return }
                self.pendingID=nil
                self.verifying=false
                guard result=="delivering" else { self.listen();return }
                do {
                    let audio=AVAudioSession.sharedInstance()
                    try audio.setCategory(.playback,mode:.default,options:[.mixWithOthers])
                    try audio.setActive(true)
                    self.player=next
                    self.playingID=id
                    next.delegate=self
                    guard next.prepareToPlay(),next.play() else { throw URLError(.cannotDecodeContentData) }
                    self.state="Playing"
                    // Report the native output route only after the audio clock advances.
                    DispatchQueue.main.asyncAfter(deadline:.now()+0.15) {
                        if self.player===next && next.isPlaying && next.currentTime>0 {
                            self.report(base,id,"playing")
                        }
                    }
                } catch {
                    self.report(base,id,"failed")
                    self.finishPlayback()
                    self.state="Playback interrupted"
                    self.listen()
                }
            }
        } catch {
            report(base,id,"failed")
            retryLater()
        }
    }

    func urlSession(_ session:URLSession,task finished:URLSessionTask,didCompleteWithError error:Error?) {
        guard error != nil,task?.taskIdentifier==finished.taskIdentifier else { return }
        task=nil
        retryLater()
    }

    private func retryLater() {
        guard address != nil else { return }
        failures+=1
        state="Reconnecting"
        let work=DispatchWorkItem { [weak self] in self?.listen() }
        retry?.cancel();retry=work
        DispatchQueue.main.asyncAfter(deadline:.now()+Double(min(12,failures*2)),execute:work)
    }
    func urlSessionDidFinishEvents(forBackgroundURLSession session:URLSession) {
        let callback=completion; completion=nil; callback?()
    }
    private func finishPlayback() {
        guard player != nil else { return }
        player?.stop();player=nil;playingID=nil
        try? AVAudioSession.sharedInstance().setActive(false,options:.notifyOthersOnDeactivation)
    }
    func audioPlayerDidFinishPlaying(_ player:AVAudioPlayer,successfully flag:Bool) {
        guard self.player===player,let id=playingID,let base=address else { return }
        report(base,id,flag ? "ended":"failed")
        finishPlayback()
        state="Listening"
        listen()
    }
    @objc private func interrupted(_ n:Notification) {
        guard (n.userInfo?[AVAudioSessionInterruptionTypeKey] as? NSNumber)?.uintValue==AVAudioSession.InterruptionType.began.rawValue else { return }
        if let p=player {audioPlayerDidFinishPlaying(p,successfully:false)}
    }
    @objc private func routeChanged(_ n:Notification) {
        if (n.userInfo?[AVAudioSessionRouteChangeReasonKey] as? NSNumber)?.uintValue==AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue,
           let p=player {audioPlayerDidFinishPlaying(p,successfully:false)}
    }
}
