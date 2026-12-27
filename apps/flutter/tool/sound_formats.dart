import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/speech/format_check.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/native_music.dart'
    if (dart.library.js_interop) 'package:wordperch_playground/speech/web_music.dart';

const _types = {
  'm4b': 'audio/mp4',
  'm4a': 'audio/mp4',
  'mp3': 'audio/mpeg',
  'flac': 'audio/flac',
  'ogg': 'audio/ogg',
  'opus': 'audio/ogg; codecs=opus',
};
const _chapters = [4.0, 9.5], _length = 12.0;

void _say(String text) {
  debugPrint('two-sounds: $text');
  if (!kIsWeb) stdout.writeln('two-sounds: $text');
}

class _File implements MusicSound {
  _File(this.type, this.bytes);
  final String type;
  final Uint8List bytes;
  @override
  Uri get address => Uri.parse(
    'data:${type.replaceAll(' ', '')};base64,${base64Encode(bytes)}',
  );
  @override
  Future<({int length, String type})> open() async =>
      (length: bytes.length, type: type);
  @override
  Future<Uint8List> read(int from, int count) async =>
      Uint8List.sublistView(bytes, from, min(bytes.length, from + count));
  @override
  void close() {}
}

Future<void> _rest(double seconds) =>
    Future.delayed(Duration(milliseconds: (seconds * 1000).round()));

Completer<void>? _touch;

Future<void> _touched() =>
    kIsWeb ? (_touch = Completer.sync()).future : Future.value();

Future<bool> _plays(String name, String type) async {
  final data = await rootBundle.load('assets/formats/tale.$name');
  final output = makeMusicOutput(), signals = <String>[];
  var at = 0.0;
  double? length;
  output
    ..onPlace = ((seconds, whole) {
      at = seconds;
      length = whole ?? length;
    })
    ..onSignal = (signal) => signals.add(signal.name);
  final notes = <String>[];
  final loaded = await output
      .load(_File(type, data.buffer.asUint8List()))
      .timeout(const Duration(seconds: 15), onTimeout: () => false);
  if (!loaded) notes.add('did not load');
  output.volume(1);
  await _touched();
  output.play();
  await _rest(3);
  if (at < 1) notes.add('stood at $at after 3 s');
  if (((length ?? 0) - _length).abs() > 1) notes.add('length $length');
  for (final start in _chapters) {
    output.seek(start);
    await _rest(1.5);
    if (at < start + .3 || at > start + 2.2) {
      notes.add('chapter at $start went to $at');
    }
  }
  await _rest(2.5);
  if (!signals.contains('ended')) notes.add('no end');
  output.dispose();
  final told = !playsHere(name), plays = notes.isEmpty;
  _say(
    '${plays ? 'ok' : 'NOT'} $name'
    '${plays ? '' : ' (${[...notes, ...signals].join(', ')})'}'
    '${told ? ', and the reader is told that it doesn’t play here' : ''}',
  );
  return plays != told;
}

Future<void> _start() async {
  FormatCheck.whenNeeded();
  for (final name in _types.keys) {
    playsHere(name);
  }
  await _rest(2.5);
  var well = true;
  for (final MapEntry(:key, :value) in _types.entries) {
    try {
      well &= await _plays(key, value);
    } on Object catch (error) {
      well = false;
      _say('NOT $key ($error)');
    }
  }
  _say(well ? 'all passed' : 'failed');
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  var started = false;
  void start() {
    if (started) return;
    started = true;
    unawaited(_start());
  }

  runApp(
    Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) {
        start();
        if (_touch case final touch? when !touch.isCompleted) touch.complete();
      },
      child: const SizedBox.expand(),
    ),
  );
  if (!kIsWeb) start();
}
