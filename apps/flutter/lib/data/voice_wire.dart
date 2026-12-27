import 'dart:async';
import 'dart:convert';

import 'api.dart' show Json;
import 'api/models.g.dart';

export 'api/models.g.dart'
    show
        VoiceAction,
        VoiceAnswer,
        VoiceAt,
        VoiceCancel,
        VoiceCard,
        VoiceChooseReplies,
        VoiceClientMessage,
        VoiceConfirm,
        VoiceConnected,
        VoiceDenied,
        VoiceDropped,
        VoiceEnd,
        VoiceEnded,
        VoiceHeard,
        VoiceListen,
        VoiceMissed,
        VoiceMute,
        VoiceMuteWhy,
        VoiceOpen,
        VoiceOutOfSight,
        VoiceOutcome,
        VoicePage,
        VoicePainted,
        VoicePerformed,
        VoicePlace,
        VoicePlayed,
        VoicePurpose,
        VoiceQuestion,
        VoiceReplies,
        VoiceSaved,
        VoiceServerMessage,
        VoiceShow,
        VoiceSpeaking,
        VoiceSpeech,
        VoiceStep,
        VoiceStopped,
        VoiceText,
        VoiceThinking,
        VoiceThinkingSource,
        VoiceTouch,
        VoiceUnclear,
        VoiceWorking,
        VoiceWrote;

String encodeVoice(VoiceClientMessage message) => jsonEncode(message.toJson());

VoiceServerMessage? decodeVoice(String frame) {
  try {
    return VoiceServerMessage.fromJson(jsonDecode(frame) as Json);
  } on FormatException {
    return null;
  } on TypeError {
    return null;
  }
}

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
