import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/server_speech.dart';
import 'package:wordperch_playground/domain/server_voice.dart';
import 'package:wordperch_playground/domain/timed_reading.dart';
import 'package:wordperch_playground/reader/passage_player.dart';
import 'package:wordperch_playground/speech/audio.dart';

const _type = 'multipart/mixed; boundary=line';
const _text = 'The ferry was late.';
const Passage _passage = (
  edition: 'one',
  href: 'chapter-1',
  start: 100,
  end: 119,
  speaker: 'sample',
  voice: 'mara',
  speed: 100,
);

Uint8List _reply(List<Object> parts, {bool ends = true}) {
  final out = BytesBuilder();
  for (final part in parts) {
    final body = part is List<int> ? part : utf8.encode(jsonEncode(part));
    final kind = part is List<int> ? 'audio/mpeg' : 'application/json';
    out
      ..add(
        ascii.encode(
          '--line\r\nContent-Type: $kind\r\n'
          'Content-Length: ${body.length}\r\n\r\n',
        ),
      )
      ..add(body)
      ..add(ascii.encode('\r\n'));
  }
  if (ends) out.add(ascii.encode('--line--\r\n'));
  return out.takeBytes();
}

Map<String, Object> _word(int start, int end, int from, int to) => {
  'start': start,
  'end': end,
  'fromMs': from,
  'toMs': to,
};

final _timed = _reply([
  {'audio': 'audio/mpeg', 'wordTimes': true},
  {
    'words': [_word(100, 103, 0, 200), _word(104, 109, 210, 600)],
  },
  [1, 2, 13, 10, 45, 45],
  {
    'words': [_word(114, 118, 900, 1300)],
  },
  [3, 4],
]);

class _Output implements AudioOutput {
  late AudioProgress progress;
  Completer<bool>? _playing;
  @override
  void prepare() {}
  @override
  Future<bool> play(Uint8List audio, String type, AudioProgress onProgress) {
    progress = onProgress;
    return (_playing = Completer()).future;
  }

  @override
  void stop() {
    if (_playing case final playing? when !playing.isCompleted) {
      playing.complete(false);
    }
  }

  @override
  void dispose() => stop();
}

void main() {
  Api api(Future<http.Response> Function(http.Request request) answer) =>
      Api(Uri.parse('https://books.example'), client: MockClient(answer));

  test('the audio is joined and every word has its time', () {
    final reading = timedReading(_timed, _type)!;
    expect(reading.type, 'audio/mpeg');
    expect(reading.audio, [1, 2, 13, 10, 45, 45, 3, 4]);
    expect(reading.words, hasLength(3));
    expect(wordSpokenAt(reading.words, 50)!.start, 100);
    expect(wordSpokenAt(reading.words, 700)!.start, 104);
    expect(wordSpokenAfter(reading.words, 1300), isNull);
  });

  test('words the server left out are marked together, in their own time', () {
    const known = <SpokenWord>[(start: 104, end: 109, from: 300, to: 600)];
    final whole = withoutGaps(known, _text, 100);
    expect(
      [for (final word in whole) (word.start - 100, word.end - 100, word.from)],
      [(0, 3, 0), (4, 9, 300), (10, 19, 600)],
    );
    expect(withoutGaps(const [], _text, 100), isEmpty);
  });

  test('a reading that stopped early is not played as if it were whole', () {
    final cut = _reply([
      {'audio': 'audio/mpeg', 'wordTimes': true},
      [1, 2],
    ], ends: false);
    expect(timedReading(cut, _type), isNull);
    expect(timedReading(_timed.sublist(0, 200), _type), isNull);
    expect(timedReading(_timed, 'audio/mpeg'), isNull);
  });

  test('an older server is asked once, then read without times', () async {
    final asked = <String>[];
    final speech = ServerSpeech(
      api((request) async {
        asked.add(request.url.path.split('/').last);
        return request.url.path.endsWith('timed')
            ? http.Response('{"code":"not_found"}', 404)
            : http.Response.bytes(
                [7],
                200,
                headers: {'content-type': 'audio/mpeg'},
              );
      }),
    );
    for (var i = 0; i < 2; i++) {
      final audio = await speech.read(_passage, Completer());
      expect(audio.words, isEmpty);
      expect(audio.audio, [7]);
    }
    expect(asked, ['timed', 'readings', 'readings']);
  });

  testWidgets('a word is marked when it is spoken, never before', (
    tester,
  ) async {
    final output = _Output(), marked = <String>[];
    final player = PassagePlayer(
      ServerSpeech(
        api(
          (_) async => http.Response.bytes(
            _timed,
            200,
            headers: {'content-type': _type},
          ),
        ),
      ),
      output,
    );
    final done = player.speak(
      _passage,
      _text,
      (start, end) => marked.add(_text.substring(start, end)),
    );
    await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    await tester.pump();
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 20)),
    );
    await tester.pump();
    expect(player.exact, isTrue);
    output.progress(.1, 100);
    expect(marked.last, 'The');
    await tester.pump(const Duration(milliseconds: 100));
    expect(marked.last, 'The');
    await tester.pump(const Duration(milliseconds: 20));
    expect(marked.last, 'ferry');
    await tester.pump(const Duration(milliseconds: 420));
    expect(marked.last, 'was');
    player.stop();
    await tester.pump(const Duration(seconds: 2));
    expect(marked.last, 'was');
    expect(await done, isFalse);
    player.dispose();
  });
}
