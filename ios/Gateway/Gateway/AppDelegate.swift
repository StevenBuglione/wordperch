import SwiftUI
import UIKit

final class GatewayDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey:Any]? = nil) -> Bool {
        AssistantAudio.shared.restore()
        return true
    }
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier:String,
                     completionHandler:@escaping () -> Void) {
        if identifier == AssistantAudio.identifier { AssistantAudio.shared.restore(completion:completionHandler) }
        else { completionHandler() }
    }
}

@main
struct PerchGatewayApp: App {
    @UIApplicationDelegateAdaptor(GatewayDelegate.self) private var delegate
    @StateObject private var runtime = GatewayRuntime()
    var body: some Scene {
        WindowGroup {
            GatewayHome(runtime:runtime)
                .task { runtime.reconnectOnLaunch() }
        }
    }
}

struct GatewayHome: View {
    @ObservedObject var runtime: GatewayRuntime

    var body: some View {
        NavigationStack(path: Binding(get:{ runtime.active.map { [$0] } ?? [] }, set:{ runtime.select($0.last) })) {
            List {
                Section("Your apps") {
                    ForEach(runtime.apps) { module in
                        NavigationLink(value:module.id) {
                            HStack(spacing:16) {
                                Image(systemName:module.icon).font(.title2).foregroundStyle(Color.accentColor)
                                    .frame(width:44,height:44).background(.tint.opacity(0.12),in:RoundedRectangle(cornerRadius:12))
                                VStack(alignment:.leading, spacing:3) {
                                    Text(module.name).font(.headline)
                                    Text(module.summary).font(.subheadline).foregroundStyle(.secondary)
                                }
                            }.padding(.vertical,5)
                        }
                    }
                }
                DirectSection(device:runtime.direct)
                ConnectionSection(link:runtime.link,start:runtime.startCompanion)
            }
            .navigationTitle("Perch Gateway")
            .navigationDestination(for:String.self) { id in
                if let app = runtime.apps.first(where: { $0.id == id }) {
                    app.screen().navigationTitle(app.name).navigationBarTitleDisplayMode(.inline)
                }
            }
        }

    }
}

struct ConnectionSection: View {
    @ObservedObject var link: GlassesLink
    let start: () -> Void
    var body: some View {
        Section {
            Label(link.status, systemImage:link.shown > 0 ? "eyeglasses" : "antenna.radiowaves.left.and.right")
            if let input = link.lastInput { LabeledContent("Last glasses input", value:input) }
            Button(link.running ? "End companion session" : "Start companion session") {
                if link.running { link.stop() } else { start() }
            }
        } header: { Text("Even Hub companion") }
        footer: { Text("Connect Tailscale and open the Perch Gateway companion in Even Hub. You can also use the apps on this iPhone by themselves.") }
    }
}

struct DirectSection: View {
    @ObservedObject var device: DirectGlasses
    var body: some View {
        Section {
            Label(device.status, systemImage:"eyeglasses")
            if !device.ready {
                Button("Find G2 glasses") { device.find(.g2) }.disabled(device.scanning || device.connecting)
                if device.hasSavedGlasses {
                    Button("Reconnect saved G2") { device.reconnect() }.disabled(device.scanning || device.connecting)
                }
            } else {
                LabeledContent("Display",value:device.displayStatus)
                LabeledContent("Ring",value:device.ringStatus)
                Button("Find R1 ring") { device.find(.r1) }.disabled(device.scanning)
                if !device.lastGesture.isEmpty { LabeledContent("Last gesture",value:device.lastGesture) }
            }
            if device.connecting {
                Text("Keep Perch open and accept the iPhone’s Bluetooth pairing prompts for both temples.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
            if !device.discovery.isEmpty { Text(device.discovery).foregroundStyle(.secondary) }
            ForEach(device.devices) { candidate in
                Button("Connect " + candidate.name) { device.connect(candidate) }
            }
            if device.engaged { Button("Disconnect devices") { device.stop() } }
            if !device.events.isEmpty {
                DisclosureGroup("Session activity") {
                    ForEach(Array(device.events.enumerated()),id:\.offset) { item in
                        Text(item.element).font(.footnote)
                    }
                }
            }
        } header: { Text("Direct Bluetooth") }
        footer: { Text("Double-tap to go back. Open Quick actions → Perch apps to switch apps. Hold the R1, speak and tap to send. In Tally, the gateway repeats your words to check audio.") }
    }
}
