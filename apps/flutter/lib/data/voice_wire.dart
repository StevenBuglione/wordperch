import 'dart:async';

/// One reader session, scoped to WordPerch. Commands are JSON text and the
/// only other frame type is 24 kHz mono PCM16. No upstream provider URL.
abstract interface class VoiceWire {
  Stream<Object> get frames;
  void send(Object message);
  void close();
}

class VoiceChannel implements VoiceWire {
  VoiceChannel(this.onClose);
  final void Function() onClose;
  final _frames = StreamController<Object>();
  @override
  Stream<Object> get frames => _frames.stream;
  void Function(Object)? write;
  void Function()? disconnect;
  bool get closed => _frames.isClosed;
  void receive(Object frame) {
    if (!closed) _frames.add(frame);
  }

  @override
  void send(Object message) {
    if (closed) return;
    try {
      write?.call(message);
    } on Object {
      close();
    }
  }

  @override
  void close() {
    if (closed) return;
    unawaited(_frames.close());
    onClose();
    disconnect?.call();
    disconnect = null;
    write = null;
  }
}
