import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/native_music.dart'
    if (dart.library.js_interop) 'package:wordperch_playground/speech/web_music.dart';

const _rate = 8000;

void _say(String text) {
  debugPrint('two-sounds: $text');
  if (!kIsWeb) stdout.writeln('two-sounds: $text');
}

Uint8List _tone(int seconds, double pitch) {
  final samples = seconds * _rate;
  final data = ByteData(44 + samples * 2);
  void word(int at, String text) {
    for (var i = 0; i < 4; i++) {
      data.setUint8(at + i, text.codeUnitAt(i));
    }
  }

  word(0, 'RIFF');
  data.setUint32(4, 36 + samples * 2, Endian.little);
  word(8, 'WAVE');
  word(12, 'fmt ');
  data
    ..setUint32(16, 16, Endian.little)
    ..setUint16(20, 1, Endian.little)
    ..setUint16(22, 1, Endian.little)
    ..setUint32(24, _rate, Endian.little)
    ..setUint32(28, _rate * 2, Endian.little)
    ..setUint16(32, 2, Endian.little)
    ..setUint16(34, 16, Endian.little);
  word(36, 'data');
  data.setUint32(40, samples * 2, Endian.little);
  for (var i = 0; i < samples; i++) {
    data.setInt16(
      44 + i * 2,
      (sin(2 * pi * pitch * i / _rate) * 3000).round(),
      Endian.little,
    );
  }
  return data.buffer.asUint8List();
}

class _Tone implements MusicSound {
  _Tone(int seconds, double pitch) : bytes = _tone(seconds, pitch);
  final Uint8List bytes;
  @override
  Uri get address => Uri.parse('data:audio/wav;base64,${base64Encode(bytes)}');
  @override
  Future<({int length, String type})> open() async =>
      (length: bytes.length, type: 'audio/wav');
  @override
  Future<Uint8List> read(int from, int count) async =>
      Uint8List.sublistView(bytes, from, min(bytes.length, from + count));
  @override
  void close() {}
}

class _Heard {
  _Heard(this.name) {
    output
      ..onPlace = ((seconds, _) => at = seconds)
      ..onSignal = signals.add;
  }
  final String name;
  final output = makeMusicOutput();
  final signals = <MusicSignal>[];
  double at = 0;
}

Future<void> _rest(double seconds) =>
    Future.delayed(Duration(milliseconds: (seconds * 1000).round()));

Future<bool> _check() async {
  final book = _Heard('book'), music = _Heard('music');
  var well = true;
  void expect(String what, bool held) {
    final places =
        'book ${book.at.toStringAsFixed(1)} music ${music.at.toStringAsFixed(1)}';
    _say('${held ? 'ok' : 'NOT'} $what ($places)');
    well &= held;
  }

  expect(
    'both load',
    await book.output.load(_Tone(14, 330)) &&
        await music.output.load(_Tone(60, 220)),
  );
  book.output
    ..volume(1)
    ..play();
  music.output
    ..volume(.2)
    ..play();
  await _rest(5);
  expect('both sound at once', book.at > 2 && music.at > 2);
  var from = book.at;
  music.output.pause();
  await _rest(.5);
  var still = music.at;
  await _rest(2.5);
  expect(
    'the book goes on while the music waits',
    book.at - from > 1.5 && music.at - still < .3,
  );
  book.output.pause();
  music.output.play();
  await _rest(.5);
  still = book.at;
  from = music.at;
  await _rest(2.5);
  expect(
    'the music goes on while the book waits',
    music.at - from > 1.5 && book.at - still < .3,
  );
  book.output
    ..seek(12)
    ..play();
  from = music.at;
  await _rest(4);
  expect(
    'the music outlasts the end of the book',
    book.signals.contains(MusicSignal.ended) && music.at - from > 2.5,
  );
  await book.output.load(_Tone(40, 330));
  book.output
    ..volume(1)
    ..rate(3)
    ..seek(20)
    ..play();
  await _rest(2);
  from = book.at;
  final since = Stopwatch()..start();
  await _rest(3);
  final times = (book.at - from) * 1000 / since.elapsedMilliseconds;
  expect(
    'the next file starts partway in, three times as fast '
    '(${times.toStringAsFixed(2)})',
    from >= 20 && times > 2.4 && times < 3.6,
  );
  book.output.dispose();
  music.output.dispose();
  _say('book ${book.signals.map((s) => s.name).join(' ')}');
  _say('music ${music.signals.map((s) => s.name).join(' ')}');
  return well;
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  var started = false;
  Future<void> start() async {
    if (started) return;
    started = true;
    try {
      _say(await _check() ? 'all passed' : 'failed');
    } on Object catch (error) {
      _say('failed $error');
    }
  }

  runApp(
    Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) => unawaited(start()),
      child: const SizedBox.expand(),
    ),
  );
  if (!kIsWeb) unawaited(start());
}
