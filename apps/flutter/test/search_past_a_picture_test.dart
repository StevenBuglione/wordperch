import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reader_lookup.dart';

const _sections = {
  'cover': '',
  'one': 'Corin mended a net.',
  'two': 'Later Corin slept.',
  'three': 'Corin woke.',
};

void main() {
  test(
    'A cover page without words does not end the search in a book',
    () async {
      const copy = {
        'editionId': 'e',
        'sourceSha256': 's',
        'textVersion': 'v',
        'title': 'The Lantern',
      };
      final blocks = [
        for (final (i, MapEntry(key: href, value: text))
            in _sections.entries.indexed)
          {
            'id': '$i',
            'href': href,
            'spineIndex': i,
            'start': 0,
            'end': text.length,
            'sha256': '${sha256.convert(utf8.encode(text))}',
          },
      ];
      final asked = <String>[];
      final api = Api(
        Uri.parse('https://server.example/'),
        client: MockClient((request) async {
          asked.add(request.url.pathSegments.last);
          return http.Response(
            jsonEncode(
              request.url.path.endsWith('reach')
                  ? {'href': 'two', 'offset': 18, 'done': false}
                  : {
                      'descriptor': blocks[int.parse(asked.last)],
                      'text': _sections.values.elementAt(int.parse(asked.last)),
                    },
            ),
            200,
            headers: const {'content-type': 'application/json; charset=utf-8'},
          );
        }),
      );
      addTearDown(api.close);
      final search = ReaderLookup(
        Editions(api),
        Edition.fromJson(copy, {...copy, 'blocks': blocks}),
        Progress(api, 'e', 'u'),
        'b',
      );
      final hits = await search.search('corin', 2, 18).toList();
      expect(
        [for (final hit in hits) (hit.chapter, hit.offset)],
        [(1, 0), (2, 6)],
      );
      expect(asked, ['reach', '1', '2'], reason: 'nothing ahead is fetched');
    },
  );
}
