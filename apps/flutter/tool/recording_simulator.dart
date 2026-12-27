import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/audiobooks.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/reader/now_playing.dart';
import 'package:wordperch_playground/speech/music_output.dart';
import 'package:wordperch_playground/speech/native_music.dart';

const _desk = String.fromEnvironment('DESK');
const _rate = 8000, _seconds = 240;

Uint8List _tone(double pitch, double loud) {
  const samples = _seconds * _rate;
  final data = ByteData(44 + samples * 2);
  void words(int at, String text) =>
      data.buffer.asUint8List().setAll(at, ascii.encode(text));
  words(0, 'RIFF');
  data.setUint32(4, 36 + samples * 2, Endian.little);
  words(8, 'WAVEfmt ');
  data
    ..setUint32(16, 16, Endian.little)
    ..setUint16(20, 1, Endian.little)
    ..setUint16(22, 1, Endian.little)
    ..setUint32(24, _rate, Endian.little)
    ..setUint32(28, _rate * 2, Endian.little)
    ..setUint16(32, 2, Endian.little)
    ..setUint16(34, 16, Endian.little);
  words(36, 'data');
  data.setUint32(40, samples * 2, Endian.little);
  for (var i = 0; i < samples; i++) {
    data.setInt16(
      44 + i * 2,
      (sin(2 * pi * pitch * i / _rate) * loud).round(),
      Endian.little,
    );
  }
  return data.buffer.asUint8List();
}

Future<Uint8List> _cover() async {
  const side = 600.0;
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder)
    ..drawRect(
      const Rect.fromLTWH(0, 0, side, side),
      Paint()
        ..shader = ui.Gradient.linear(
          Offset.zero,
          const Offset(side, side),
          const [Color(0xff123b5d), Color(0xffd9843b)],
        ),
    );
  TextPainter(
      text: const TextSpan(
        text: 'The Night\nFerry',
        style: TextStyle(fontSize: 96, color: Color(0xffffffff)),
      ),
      textDirection: TextDirection.ltr,
    )
    ..layout()
    ..paint(canvas, const Offset(48, 320));
  final image = await recorder.endRecording().toImage(600, 600);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  return bytes!.buffer.asUint8List();
}

class _Under implements MusicSound {
  final _bytes = _tone(220, 1500);
  @override
  Uri get address => Uri.parse('about:blank');
  @override
  Future<({int length, String type})> open() async =>
      (length: _bytes.length, type: 'audio/wav');
  @override
  Future<Uint8List> read(int from, int count) async =>
      Uint8List.sublistView(_bytes, from, min(_bytes.length, from + count));
  @override
  void close() {}
}

Future<http.Response> Function(http.Request) _server(Uint8List cover) {
  final parts = [_tone(330, 3000), _tone(392, 3000)];
  http.Response json(Object body) => http.Response(
    jsonEncode(body),
    200,
    headers: {'content-type': 'application/json'},
  );
  Map<String, Object?> chapter(int part, String title) => {
    'title': title,
    'part': part,
    'startMs': 0,
  };
  var revision = 0;
  return (request) async {
    final path = request.url.pathSegments;
    switch (path.last) {
      case 'night-ferry':
        return json({
          'audiobook': {
            'id': 'night-ferry',
            'library': 'folder-1',
            'title': 'The Night Ferry',
            'authors': ['Mara Ellison'],
            'narrator': 'Jonah Reed',
            'state': 'ready',
            'cover': true,
            'addedAt': 1700000000,
          },
          'leftOut': 0,
          'version': 'v1',
          'parts': [
            for (final part in parts)
              {
                'mediaType': 'audio/wav',
                'bytes': part.length,
                'lengthMs': _seconds * 1000,
              },
          ],
          'chapters': [chapter(0, 'The Pier'), chapter(1, 'The Crossing')],
        });
      case 'cover':
        return http.Response.bytes(
          cover,
          200,
          headers: {'content-type': 'image/png'},
        );
      case 'place':
        if (request.method == 'GET') return http.Response('', 204);
        final asked = jsonDecode(request.body) as Map<String, Object?>;
        return json({
          'part': asked['part'],
          'atMs': asked['atMs'],
          'revision': ++revision,
          'savedAt': 1700000000,
        });
    }
    final sound = parts[int.parse(path.last)];
    final asked = RegExp(
      r'bytes=(\d+)-(\d+)',
    ).firstMatch(request.headers['Range'] ?? request.headers['range'] ?? '')!;
    final from = int.parse(asked[1]!);
    final to = min(int.parse(asked[2]!), sound.length - 1);
    return http.Response.bytes(
      Uint8List.sublistView(sound, from, to + 1),
      206,
      headers: {
        'content-type': 'audio/wav',
        'content-range': 'bytes $from-$to/${sound.length}',
        'etag': '"v1"',
      },
    );
  };
}

Future<void> _run() async {
  final cover = await _cover();
  final api = Api(
    Uri.parse('https://library.example'),
    client: MockClient(_server(cover)),
  );
  final book = await RecordedBook.open(
    AudiobookShelf(api, 'alice'),
    'night-ferry',
    await ReadingSettings.open(
      null,
      read: (_) async => {},
      write: (_) async {},
    ),
  );
  book.showOutside(
    () => NowPlaying(
      book,
      () => book.recording.chapters[book.chapterHere ?? 0].title ?? '',
      () => book.cover(600),
    ),
    (
      chapter: () => null,
      play: 'Play',
      pause: 'Pause',
      back: 'Back 15 seconds',
      ahead: 'Forward 30 seconds',
      heading: 'Music',
    ),
  );
  var under = 0.0;
  final music = NativeMusic()..onPlace = (seconds, _) => under = seconds;
  await music.load(_Under());
  music
    ..volume(.2)
    ..play();
  book.toggle();
  Timer.periodic(const Duration(milliseconds: 200), (_) {
    final time = book.timeAt();
    File('$_desk/state.part')
      ..writeAsStringSync(
        jsonEncode({
          'playing': book.playing,
          'chapter': book.chapterHere,
          'seconds': (time?.gone.inMilliseconds ?? 0) / 1000,
          'under': under,
          'shown': NowPlaying.shown.value,
          'error': book.error,
        }),
      )
      ..renameSync('$_desk/state.json');
  });
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const ColoredBox(color: Color(0xff101014)));
  WidgetsBinding.instance.addPostFrameCallback(
    (_) => unawaited(
      _run().onError<Object>(
        (error, at) => File('$_desk/failed').writeAsStringSync('$error\n$at'),
      ),
    ),
  );
}
