import Flutter
import Network

final class NetworkBridge {
  private let channel: FlutterMethodChannel
  private let monitor = NWPathMonitor(requiredInterfaceType: .wifi)
  private var free = false

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/network", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, reply in
      guard call.method == "unmetered" else {
        reply(FlutterMethodNotImplemented)
        return
      }
      reply(self?.free ?? false)
    }
    monitor.pathUpdateHandler = { [weak self] path in
      guard let self else { return }
      let open = path.status == .satisfied && !path.isExpensive && !path.isConstrained
      guard open != self.free else { return }
      self.free = open
      if open { self.channel.invokeMethod("changed", arguments: nil) }
    }
    monitor.start(queue: .main)
  }

  deinit {
    monitor.cancel()
  }
}
