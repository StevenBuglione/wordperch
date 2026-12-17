import 'dart:async';
import 'dart:convert';
import 'api.dart' show Json;
import 'api/models.g.dart';

export 'api/models.g.dart'
    show
        VoiceAnswer,
        VoiceCancel,
        VoiceChooseReplies,
        VoiceClientMessage,
        VoiceConnected,
        VoiceDenied,
        VoiceDropped,
        VoiceEnd,
        VoiceEnded,
        VoiceHeard,
        VoiceListen,
        VoiceOpen,
        VoiceReplies,
        VoiceServerMessage,
        VoiceText;

/// A text frame for the voice socket.
String encodeVoice(VoiceClientMessage message) => jsonEncode(message.toJson());

/// The server's text frame, or null for one the contract doesn't describe:
/// that is ignored, like a message of a type the reader doesn't know.
VoiceServerMessage? decodeVoice(String frame) {
  try {
    return VoiceServerMessage.fromJson(jsonDecode(frame) as Json);
  } on FormatException {
    return null;
  } on TypeError {
    return null;
  }
}

/// One reader session, scoped to WordPerch. Commands are JSON text (the
/// contract's `x-wordperch-websockets`) and the only other frame type is
/// 24 kHz mono PCM16. No upstream provider URL.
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
