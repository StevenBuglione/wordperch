import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:wordperch_playground/data/voice_wire.dart';
import 'package:wordperch_playground/reader/voice/audio.dart';

class Device implements VoiceAudio {
  @override
  int delay = 0;
  final samples = <Uint8List>[];
  final drains = <void Function()>[];
  void Function(Uint8List)? capture;
  void Function()? lost;
  int hears = 0, stops = 0, releases = 0, silences = 0;
  Completer<bool>? permission;
  @override
  Future<bool> hear(void Function(Uint8List) chunk, {void Function()? lost}) {
    hears++;
    capture = chunk;
    this.lost = lost;
    return permission?.future ?? Future.value(true);
  }

  @override
  void stopHearing() {
    stops++;
  }

  @override
  void play(Uint8List pcm, void Function() drained) {
    samples.add(pcm);
    drains.add(drained);
  }

  @override
  void silence() {
    silences++;
  }

  @override
  void release() {
    releases++;
  }
}

class Socket implements VoiceWire {
  final incoming = StreamController<Object>();
  final sent = <Object>[];
  @override
  Stream<Object> get frames => incoming.stream;
  @override
  void close() => unawaited(incoming.close());
  @override
  void send(Object message) {
    sent.add(message is String ? jsonDecode(message) as Object : message);
  }

  void say(Map<String, Object> message) => incoming.add(jsonEncode(message));

  void emit(String type, {String text = '', bool done = false}) {
    incoming.add(
      jsonEncode({
        'type': type,
        ...switch (type) {
          'heard' || 'answer' => {'text': text, 'final': done},
          'denied' => {'code': 'voice_unavailable', 'reason': 'Off'},
          'dropped' => {'code': 'voice_dropped', 'reason': 'Stopped'},
          'ended' => {'reason': 'ended', 'seconds': 1},
          _ => const <String, Object>{},
        },
      }),
    );
  }
}
