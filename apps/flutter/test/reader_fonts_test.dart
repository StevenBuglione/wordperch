import 'dart:convert';
import 'dart:typed_data';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/font_cache.dart';
import 'package:wordperch_playground/data/reader_fonts.dart';
import 'package:wordperch_playground/domain/reader_font.dart';
import 'queue_fixture.dart';
import 'reader_ui_test.dart' show fixture;
import 'saved_books_test.dart' show FakeFiles;

const id = 'font-0123456789ABCDEF', other = 'font-0123456789abcd00';
final data = Uint8List.fromList([0, 1, 2, 3]);
final face = <String, dynamic>{
  'id': id,
  'style': 'Regular',
  'family': 'River',
  'size': data.length,
  'sha256': sha256.convert(data).toString(),
  'format': 'ttf',
  'fileName': 'river.ttf',
  'createdAt': 1,
};
FontCatalog catalog(Json raw) => FontCatalog(wire.ReaderFonts.fromJson(raw));

void main() {
  test(
    'matches Kotlin family names and stamps across renames, removal and replacement',
    () {
      final first = catalog({
        'fonts': [
          {...face, 'id': other, 'weight': 700, 'italic': true},
          face,
        ],
      });
      expect(first.stamp('font:River'), 'font:River|$id,$other');
      final next = catalog({
        'fonts': [
          {...face, 'id': other},
          {...face, 'family': 'Sea'},
        ],
      });
      expect(next.current('font:River|$id'), 'font:Sea');
      expect(next.current('font:River'), 'font:River');
      expect(next.current('font:River|missing'), 'newsreader');
      expect(next.stamp('inter'), 'inter');
    },
  );
  test(
    'files are constrained to existing per-reader index names and server font IDs',
    () {
      expect(fileName('fonts-reader_1.json'), 'fonts-reader_1.json');
      expect(fileName('$id.font'), '$id.font');
      for (final path in [
        'fonts-../other.json',
        '$id.font/..',
        'font-.font',
        'book.font',
      ]) {
        expect(() => fileName(path), throwsArgumentError);
      }
    },
  );
  test(
    'cache reopens offline, refuses damaged bytes, removes deleted faces',
    () async {
      final files = FakeFiles(), store = MemoryStore(), aliases = <String>[];
      final cache = FontCache('u', store, files);
      var online = true, exists = true, downloads = 0;
      final api = fixture(
        intercept: (r) async {
          if (!online) return http.Response('', 503);
          if (r.url.path.endsWith('/fonts')) {
            return http.Response(
              jsonEncode({
                'fonts': [if (exists) face],
              }),
              200,
            );
          }
          if (r.url.path.endsWith(id)) {
            downloads++;
            return http.Response.bytes(data, 200);
          }
          return null;
        },
      );
      ReaderFonts library() => ReaderFonts(
        api,
        'u',
        cache: cache,
        register: (alias, faces) async {
          aliases.add(alias);
          expect(faces.single, data);
        },
      );
      final initial = library();
      const choice = 'font:River|$id';
      await Future.wait([initial.load(choice), initial.load(choice)]);
      expect(downloads, 1);
      expect(aliases.length, 1);
      expect(store.data['fonts.kept.u'], id);
      expect(files.data['$id.font'], base64Encode(data));
      expect(await FontCache('unrelated', store, files).restore(), isNull);
      online = false;
      expect(await library().load(choice), aliases.first);
      files.data['$id.font'] = 'AQIDBA==';
      await expectLater(library().load(choice), throwsA(isA<ApiFailure>()));
      online = true;
      expect(await library().load(choice), aliases.first);
      expect(downloads, 2);
      exists = false;
      final removed = library();
      await removed.refresh();
      expect(await removed.load(choice), isNull);
      expect(files.data.containsKey('$id.font'), isFalse);
      expect(store.data['fonts.kept.u'], '');
    },
  );
  test(
    'display uses its own font endpoints with no cache, uploads or deletes',
    () async {
      final files = FakeFiles();
      final api = fixture(
        tv: true,
        intercept: (r) async {
          expect(r.url.path, startsWith('/api/v2/display/me/fonts'));
          expect(r.method, 'GET');
          return r.url.path.endsWith(id)
              ? http.Response.bytes(data, 200)
              : http.Response(
                  jsonEncode({
                    'fonts': [face],
                  }),
                  200,
                );
        },
      );
      final lib = ReaderFonts(
        api,
        'u',
        cache: FontCache('u', MemoryStore(), files),
        register: (_, _) async {},
      );
      expect(await lib.load('font:River'), isNotNull);
      await expectLater(lib.remove(id), throwsUnsupportedError);
      await expectLater(lib.upload(data), throwsUnsupportedError);
      expect(files.data, isEmpty);
    },
  );
  test(
    'only validated files reach the font loader and uploads use the binary route',
    () async {
      var uploads = 0, loads = 0;
      final api = fixture(
        intercept: (r) async {
          if (r.method == 'POST') {
            expect(r.headers['content-type'], 'application/octet-stream');
            expect(r.bodyBytes, data);
            expect(r.url.queryParameters['name'], '');
            uploads++;
            return http.Response(jsonEncode(face), 201);
          }
          return r.url.path.endsWith(id)
              ? http.Response.bytes([4, 3, 2, 1], 200)
              : http.Response(
                  jsonEncode({
                    'fonts': [face],
                  }),
                  200,
                );
        },
      );
      final fonts = ReaderFonts(
        api,
        'u',
        register: (_, _) async {
          loads++;
        },
      );
      await fonts.upload(data);
      await expectLater(
        fonts.upload(Uint8List(10485761)),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(fonts.load('font:River'), throwsA(isA<ApiFailure>()));
      await expectLater(
        api.call(Operation.readerFonts, fontFile: data),
        throwsArgumentError,
      );
      expect(uploads, 1);
      expect(loads, 0);
    },
  );
}
