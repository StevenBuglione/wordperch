import AVFoundation
import Flutter
import UIKit

final class CodeScanner: NSObject {
  private let channel: FlutterMethodChannel
  private let work = DispatchQueue(label: "com.wordperch.app.scanner", qos: .userInitiated)
  private let session = AVCaptureSession()
  private weak var picture: ScannerPicture?
  private var wanted = false
  private var last: (text: String, at: Date)?

  init(_ registrar: FlutterApplicationRegistrar) {
    channel = FlutterMethodChannel(name: "wordperch/scanner", binaryMessenger: registrar.messenger())
    super.init()
    registrar.register(self, withId: "wordperch/scanner")
    channel.setMethodCallHandler { [weak self] call, reply in
      guard let self else { reply(nil); return }
      switch call.method {
      case "available":
        reply(Self.available)
      case "start":
        self.start { reply($0) }
      case "stop":
        self.stop()
        reply(nil)
      case "settings":
        if let settings = URL(string: UIApplication.openSettingsURLString) {
          UIApplication.shared.open(settings)
        }
        reply(nil)
      default:
        reply(FlutterMethodNotImplemented)
      }
    }
    NotificationCenter.default.addObserver(
      self, selector: #selector(stop), name: UIApplication.didEnterBackgroundNotification, object: nil)
  }

  private func start(_ done: @escaping (String) -> Void) {
    wanted = true
    last = nil
    #if targetEnvironment(simulator)
    done("ready")
    rehearse()
    #else
    switch AVCaptureDevice.authorizationStatus(for: .video) {
    case .authorized:
      run(done)
    case .notDetermined:
      AVCaptureDevice.requestAccess(for: .video) { allowed in
        DispatchQueue.main.async {
          guard self.wanted, allowed else { done("refused"); return }
          self.run(done)
        }
      }
    default:
      done("refused")
    }
    #endif
  }

  @objc private func stop() {
    wanted = false
    work.async { if self.session.isRunning { self.session.stopRunning() } }
  }

  private func seen(_ text: String, _ place: CGRect?) {
    guard wanted else { return }
    if let last, last.text == text, Date().timeIntervalSince(last.at) < 2 {
      self.last?.at = Date()
      return
    }
    last = (text, Date())
    var message: [String: Any] = ["text": text]
    if let place, let size = picture?.bounds.size, size.width > 0, size.height > 0 {
      message["left"] = Double(place.minX / size.width)
      message["top"] = Double(place.minY / size.height)
      message["width"] = Double(place.width / size.width)
      message["height"] = Double(place.height / size.height)
    }
    channel.invokeMethod("seen", arguments: message)
  }

  #if targetEnvironment(simulator)
  private static let rehearsed = ProcessInfo.processInfo.environment["WORDPERCH_SCAN"]
  private static var available: Bool { rehearsed != nil }

  private func rehearse() {
    DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
      guard self.wanted, let text = Self.rehearsed else { return }
      let size = self.picture?.bounds.size ?? .zero
      let side = min(size.width, size.height) * 0.46
      self.picture?.show(text, side: side)
      self.seen(text, CGRect(
        x: (size.width - side) / 2, y: size.height * 0.46 - side / 2, width: side, height: side))
    }
  }
  #else
  private static var camera: AVCaptureDevice? {
    AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
  }
  private static var available: Bool { camera != nil }

  private func run(_ done: @escaping (String) -> Void) {
    work.async {
      let ready = self.prepare()
      if ready { self.session.startRunning() }
      DispatchQueue.main.async {
        if !self.wanted { self.stop() }
        done(ready ? "ready" : "missing")
      }
    }
  }

  private func prepare() -> Bool {
    if !session.inputs.isEmpty { return true }
    guard let camera = Self.camera, let input = try? AVCaptureDeviceInput(device: camera) else { return false }
    let output = AVCaptureMetadataOutput()
    session.beginConfiguration()
    defer { session.commitConfiguration() }
    guard session.canAddInput(input), session.canAddOutput(output) else { return false }
    session.addInput(input)
    session.addOutput(output)
    guard output.availableMetadataObjectTypes.contains(.qr) else {
      session.removeInput(input)
      session.removeOutput(output)
      return false
    }
    output.metadataObjectTypes = [.qr]
    output.setMetadataObjectsDelegate(self, queue: .main)
    return true
  }
  #endif
}

extension CodeScanner: AVCaptureMetadataOutputObjectsDelegate {
  func metadataOutput(
    _ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject], from connection: AVCaptureConnection
  ) {
    for case let code as AVMetadataMachineReadableCodeObject in objects {
      guard let text = code.stringValue else { continue }
      seen(text, picture?.preview.transformedMetadataObject(for: code)?.bounds)
      return
    }
  }
}

extension CodeScanner: FlutterPlatformViewFactory {
  func create(withFrame frame: CGRect, viewIdentifier id: Int64, arguments: Any?) -> FlutterPlatformView {
    let picture = ScannerPicture(frame: frame)
    picture.preview.session = session
    picture.preview.videoGravity = .resizeAspectFill
    self.picture = picture
    return picture
  }
}

final class ScannerPicture: UIView, FlutterPlatformView {
  private var turning: AVCaptureDevice.RotationCoordinator?
  private var watch: NSKeyValueObservation?

  override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
  var preview: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }

  func view() -> UIView { self }

  override func layoutSubviews() {
    super.layoutSubviews()
    guard turning == nil,
          let camera = (preview.session?.inputs.first as? AVCaptureDeviceInput)?.device else { return }
    let coordinator = AVCaptureDevice.RotationCoordinator(device: camera, previewLayer: preview)
    turning = coordinator
    watch = coordinator.observe(
      \.videoRotationAngleForHorizonLevelPreview, options: [.initial, .new]
    ) { [weak self] coordinator, _ in
      let angle = coordinator.videoRotationAngleForHorizonLevelPreview
      DispatchQueue.main.async {
        guard let connection = self?.preview.connection,
              connection.isVideoRotationAngleSupported(angle) else { return }
        connection.videoRotationAngle = angle
      }
    }
  }

  #if targetEnvironment(simulator)
  func show(_ text: String, side: CGFloat) {
    guard let filter = CIFilter(name: "CIQRCodeGenerator") else { return }
    filter.setValue(Data(text.utf8), forKey: "inputMessage")
    guard let code = filter.outputImage else { return }
    let scale = side / code.extent.width
    let large = code.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
    guard let drawn = CIContext().createCGImage(large, from: large.extent) else { return }
    let image = UIImageView(image: UIImage(cgImage: drawn))
    image.frame = CGRect(x: (bounds.width - side) / 2, y: bounds.height * 0.46 - side / 2, width: side, height: side)
    addSubview(image)
  }
  #endif
}
