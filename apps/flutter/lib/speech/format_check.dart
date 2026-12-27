import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../data/plays_here.dart';
import 'music_output.dart';
import 'native_music.dart' if (dart.library.js_interop) 'web_music.dart';

const _limit = Duration(seconds: 2);
const _certain = ('m4a', 'audio/mp4');
const _types = {
  'ogg': 'audio/ogg; codecs=vorbis',
  'opus': 'audio/ogg; codecs=opus',
};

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

class FormatCheck {
  FormatCheck({KnowsSound? knows, OpensSound? opens})
    : _knows = knows ?? soundKnown,
      _opens = opens ?? soundOpens;
  final KnowsSound _knows;
  final OpensSound? _opens;
  final _asked = <String, Future<void>>{};

  static final _here = FormatCheck();
  static void whenNeeded() => whenFormatNeeded = _here.ask;

  Future<void> ask(String format) => learn(format);

  Future<void> learn(String format) =>
      _asked[format] ??= !kIsWeb && defaultTargetPlatform != TargetPlatform.iOS
      ? Future.value()
      : _learn(format);

  Future<void> _learn(String format) async {
    final plays = await _found(
      format,
    ).timeout(_limit, onTimeout: () => null).catchError((Object _) => null);
    if (plays == false) {
      unheardFormats.value = {...unheardFormats.value, format};
    }
  }

  Future<bool?> _found(String format) async {
    final type = _types[format]!;
    if (await _knows(type) case final known?) return known;
    final opens = _opens;
    if (opens == null || await _knows(_certain.$2) == false) return null;
    if (!await opens(await _quiet(_certain))) return null;
    return opens(await _quiet((format, type)));
  }

  static Future<MusicSound> _quiet((String, String) kind) async {
    final (name, type) = kind;
    final data = await rootBundle.load('assets/quiet.$name');
    return _Quiet(type, data.buffer.asUint8List());
  }
}
