import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../data/plays_here.dart';
import 'music_output.dart';
import 'native_music.dart' if (dart.library.js_interop) 'web_music.dart';

typedef OpensSound = Future<bool> Function(MusicSound sound);

const _always = ('m4a', 'audio/mp4');
const _sometimes = [('ogg', 'audio/ogg'), ('opus', 'audio/ogg; codecs=opus')];

class _Quiet implements MusicSound {
  _Quiet(this.type, this.bytes);
  final String type;
  final Uint8List bytes;

  @override
  Uri get address => Uri.dataFromBytes(bytes, mimeType: type.split(';').first);
  @override
  Future<({int length, String type})> open() async =>
      (length: bytes.length, type: type);
  @override
  Future<Uint8List> read(int from, int count) async =>
      Uint8List.sublistView(bytes, from, min(bytes.length, from + count));
  @override
  void close() {}
}

Future<void> learnFormats({OpensSound opens = soundOpens}) async {
  if (!kIsWeb && defaultTargetPlatform != TargetPlatform.iOS) return;
  Future<bool> plays((String, String) kind) async {
    final (name, type) = kind;
    final data = await rootBundle.load('assets/quiet.$name');
    return opens(_Quiet(type, data.buffer.asUint8List()));
  }

  try {
    if (!await plays(_always)) return;
    unheardFormats.value = {
      for (final kind in _sometimes)
        if (!await plays(kind)) kind.$1,
    };
  } on Object catch (_) {}
}
