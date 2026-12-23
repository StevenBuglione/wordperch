import Flutter
import MetricKit
import UIKit

final class DiagnosticsBridge: NSObject, MXMetricManagerSubscriber {
  private static let store = "wordperch.diagnostics.lastRun"
  private static let most = 10, frames = 64
  private static let signals = [
    4: "SIGILL", 5: "SIGTRAP", 6: "SIGABRT", 8: "SIGFPE", 9: "SIGKILL", 10: "SIGBUS", 11: "SIGSEGV", 12: "SIGSYS",
  ]
  private let channel: FlutterMethodChannel

  init(_ messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "wordperch/diagnostics", binaryMessenger: messenger)
    super.init()
    channel.setMethodCallHandler { call, reply in
      switch call.method {
      case "lastRun":
        reply([
          "system": UIDevice.current.systemVersion,
          "model": Self.model(),
          "sinceStart": Self.sinceStart() as Any,
          "reports": Self.kept(),
        ] as [String: Any])
      case "taken":
        let count = call.arguments as? Int ?? 0
        Self.keep(Array(Self.kept().dropFirst(count)))
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
    MXMetricManager.shared.add(self)
  }

  deinit {
    MXMetricManager.shared.remove(self)
  }

  func didReceive(_ payloads: [MXMetricPayload]) {
    var found: [[String: Any]] = []
    for payload in payloads {
      let stopped = payload.applicationExitMetrics?.foregroundExitData.cumulativeMemoryResourceLimitExitCount ?? 0
      guard stopped > 0 else { continue }
      found.append(["kind": "memory_stop", "at": Self.milliseconds(payload.timeStampEnd), "errorType": "LOW_MEMORY"])
    }
    add(found)
  }

  func didReceive(_ payloads: [MXDiagnosticPayload]) {
    var found: [[String: Any]] = []
    for payload in payloads {
      let at = Self.milliseconds(payload.timeStampEnd)
      for crash in payload.crashDiagnostics ?? [] {
        found.append([
          "kind": "crash", "at": at,
          "errorType": crash.signal.flatMap { Self.signals[$0.intValue] } ?? "EXC_CRASH",
          "stack": Self.stack(crash.callStackTree),
        ])
      }
      for hang in payload.hangDiagnostics ?? [] {
        found.append([
          "kind": "hang", "at": at,
          "durationMs": Int(hang.hangDuration.converted(to: .milliseconds).value),
          "stack": Self.stack(hang.callStackTree),
        ])
      }
    }
    add(found)
  }

  private func add(_ found: [[String: Any]]) {
    guard !found.isEmpty else { return }
    DispatchQueue.main.async { [weak self] in
      Self.keep(Array((Self.kept() + found).prefix(Self.most)))
      self?.channel.invokeMethod("more", arguments: nil)
    }
  }

  private static func kept() -> [[String: Any]] {
    UserDefaults.standard.array(forKey: store) as? [[String: Any]] ?? []
  }

  private static func keep(_ reports: [[String: Any]]) {
    if reports.isEmpty {
      UserDefaults.standard.removeObject(forKey: store)
    } else {
      UserDefaults.standard.set(reports, forKey: store)
    }
  }

  private static func milliseconds(_ date: Date) -> Int { Int(date.timeIntervalSince1970 * 1000) }

  static func stack(_ tree: MXCallStackTree) -> [String] { places(tree.jsonRepresentation()) }

  static func places(_ json: Data) -> [String] {
    guard let root = try? JSONSerialization.jsonObject(with: json) as? [String: Any],
          let threads = root["callStacks"] as? [[String: Any]],
          let thread = threads.first(where: { $0["threadAttributed"] as? Bool == true }) ?? threads.first
    else { return [] }
    var lines: [String] = []
    var next = (thread["callStackRootFrames"] as? [[String: Any]])?.first
    while let frame = next, lines.count < frames {
      if let binary = frame["binaryName"] as? String,
         let address = (frame["address"] as? NSNumber)?.uint64Value,
         let offset = (frame["offsetIntoBinaryTextSegment"] as? NSNumber)?.uint64Value {
        let base = address >= offset ? address - offset : 0
        lines.append("\(binary) 0x\(String(address, radix: 16)) 0x\(String(base, radix: 16)) + \(offset)")
      }
      next = (frame["subFrames"] as? [[String: Any]])?.first
    }
    return lines
  }

  private static func model() -> String {
    var info = utsname()
    uname(&info)
    return withUnsafePointer(to: &info.machine) {
      $0.withMemoryRebound(to: CChar.self, capacity: Int(_SYS_NAMELEN)) { String(cString: $0) }
    }
  }

  private static func sinceStart() -> Int? {
    var process = kinfo_proc()
    var size = MemoryLayout<kinfo_proc>.stride
    var query = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
    guard ProcessInfo.processInfo.environment["ActivePrewarm"] != "1",
          sysctl(&query, 4, &process, &size, nil, 0) == 0 else { return nil }
    let start = process.kp_proc.p_starttime
    let began = Double(start.tv_sec) + Double(start.tv_usec) / 1_000_000
    return max(0, Int((Date().timeIntervalSince1970 - began) * 1000))
  }
}
