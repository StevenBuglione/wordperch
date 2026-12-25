import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/music_shelf.dart';
import 'package:wordperch_playground/reader/music/desk.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/music/replies.dart';

import 'support/music.dart';

MusicShelf shelf(MockClientHandler answer) {
  final api = Api(
    Uri.parse('https://server.example'),
    client: MockClient(answer),
  );
  addTearDown(api.close);
  return MusicShelf(api);
}

http.Response refused(int status, String code) =>
    http.Response('{"code":"$code"}', status);

void main() {
  test('An older server and a reader without access show nothing', () async {
    for (final (status, code) in [(404, 'not_found'), (403, 'forbidden')]) {
      final desk = MusicDesk(
        shelf((_) async => refused(status, code)),
        output: FakeOutput.new,
      );
      await desk.ready();
      expect(desk.offered, isFalse);
      desk.dispose();
    }
  });

  test('Nobody is asked for music offline, and a display may ask', () async {
    var asked = 0;
    final offline = MusicDesk(
      shelf((_) async {
        asked++;
        return refused(500, 'broken');
      }),
      allowed: false,
      output: FakeOutput.new,
    );
    await offline.ready();
    final tv = StudioLibrary('standard', music: SampleMusic()).open(tv: true);
    addTearDown(tv.close);
    expect(await MusicShelf(tv).sources(), isNotEmpty);
    expect((asked, offline.offered), (0, false));
    offline.dispose();
  });

  test('A track is fetched by range and checked', () async {
    final sound = tone();
    String? range;
    final music = shelf((request) async {
      range = request.headers['range'];
      final from = int.parse(range!.substring(6).split('-').first);
      final end = math.min(from + 1000, sound.length);
      return http.Response.bytes(
        Uint8List.sublistView(sound, from, end),
        206,
        headers: {
          'content-type': 'audio/wav',
          'content-range': 'bytes $from-${end - 1}/${sound.length}',
          'etag': '"a"',
        },
      );
    });
    final part = await music.part('wordperch-music-files', 'song', 2000, 2999);
    expect(range, 'bytes=2000-2999');
    expect(part.bytes, Uint8List.sublistView(sound, 2000, 3000));
    expect(
      (part.length, part.type, part.tag),
      (sound.length, 'audio/wav', '"a"'),
    );
  });

  test('A reply that ignores the range is refused', () async {
    for (final headers in [
      <String, String>{},
      {'content-range': 'bytes 5-9/10'},
    ]) {
      final music = shelf(
        (_) async => http.Response.bytes([1, 2], 206, headers: headers),
      );
      await expectLater(
        music.part('wordperch-music-files', 'song', 0, 9),
        throwsA(isA<ApiFailure>()),
      );
    }
  });

  test(
    'A cover is asked for once, and again after a lost connection',
    () async {
      var asked = 0;
      final music = shelf((_) async {
        asked++;
        if (asked == 1) throw http.ClientException('lost');
        return http.Response.bytes([1, 2, 3], 200);
      });
      expect(await music.cover('wordperch-music-files', 'a', 128), isNull);
      expect(await music.cover('wordperch-music-files', 'a', 128), [1, 2, 3]);
      expect(await music.cover('wordperch-music-files', 'a', 128), [1, 2, 3]);
      expect(asked, 2);
    },
  );
}
