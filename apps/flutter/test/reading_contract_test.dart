import 'dart:convert';
import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/domain/edition_map.dart';
import 'package:wordperch_playground/domain/reading_statistics.dart';
import 'package:wordperch_playground/domain/shelf_rules.dart';

typedef Json = Map<String, dynamic>;
void main() {
  final inputs =
      jsonDecode(File('../../tests/fixtures/reading.json').readAsStringSync())
          as Json;
  Iterable<Json> rows(Json map, String key) => (map[key] as List).cast<Json>();
  Map<String, String> texts(Json m, String key) => {
    for (final row in rows(m, key))
      row['file'] as String: row['canonicalText'] as String,
  };
  final chapters = texts(inputs, 'resources');
  test(
    'shared quote anchors, invalid surrogate offsets and confirmed prefix',
    () {
      for (final a in rows(inputs, 'anchors')) {
        expect(
          anchorQuote(
            chapters[a['file']]!,
            a['startUtf16'] as int,
            a['endUtf16'] as int,
          ),
          a['quote'],
        );
      }
      for (final a in rows(inputs, 'invalidOffsets')) {
        expect(validOffsets(chapters[a['file']]!, 0, a['at'] as int), false);
      }
      expect(anchorQuote('a', 0, .5), isNull);
      expect(anchorQuote('a', double.nan, 1), isNull);
      for (final v in rows(inputs['coverage'] as Json, 'vectors')) {
        expect(
          confirmedPrefixEnd(
            chapters[v['file']]!,
            (v['pairs'] as List).cast<int>(),
          ),
          v['prefix'],
        );
      }
    },
  );
  test(
    'Kotlin fixture edition remapping never chooses an ambiguous section',
    () {
      final e = inputs['editions'] as Json, old = texts(e, 'old');
      final revised = EditionMap(texts(e, 'new'));
      for (final key in ['notes', 'places', 'ranges', 'sections']) {
        for (final r in rows(e, key)) {
          final f = r['file'] as String;
          final result = switch (key) {
            'notes' => revised.locate(
              f,
              r['start'] as int,
              r['quote'] as String,
            ),
            'places' => revised.place(old[f]!, f, r['at'] as int),
            'ranges' => revised.range(
              old[f]!,
              f,
              r['start'] as int,
              r['end'] as int,
            ),
            _ => revised.section(old[f]!),
          };
          expect(
            switch (result) {
              Place p => {'file': p.file, 'at': p.at},
              LocatedRange r => {
                'file': r.file,
                'start': r.start,
                'end': r.end,
              },
              _ => result,
            },
            r['expect'],
            reason: r['why'] as String?,
          );
        }
      }
    },
  );
  test(
    'a word lookup leaves its sentence and punctuation in the original text',
    () {
      const s = 'Here. “Don’t” go! End.';
      final found = wordAt(s, 8)!;
      expect(s.substring(found.word.start, found.word.end), 'Don’t');
      expect(
        s.substring(found.sentence.start, found.sentence.end),
        ' “Don’t” go!',
      );
      expect(wordAt(s, 4), isNull);
    },
  );
  test('streak tolerance, date conversion, gaps, prologues and outliers', () {
    expect(readingStreak([1, 3, 3, 10, 14], 12), (
      days: 1,
      longest: 2,
      readToday: false,
    ));
    expect(weekday(-4), 6);
    expect(civilDate(-1), DateTime.utc(1969, 12, 31));
    expect(finishAtNoon(1), 129600);
    expect(validGoals(1000, 1441), false);
    expect(SeriesVolumes.missing([0, 1, 2.5, 4, null], 5), [2, 3, 5]);
    expect(SeriesVolumes.missing([2005]), isEmpty);
    expect(
      SeriesVolumes.skippedText([5, 3, 4]),
      "Books 3 to 5 aren't in your library",
    );
    expect(SeriesVolumes.skipped(1, 3, [1, 2, 3]), [2]);
  });
  test('collection and smart shelf validation agrees with the server', () {
    const smart = ShelfRules(
      genres: ['Fantasy'],
      formats: ['epub'],
      minHours: 2,
    );
    expect(validShelf(name: 'Fiction', kind: 'smart', rules: smart), true);
    expect(
      validShelf(name: 'Fiction', kind: 'smart', rules: smart, shared: true),
      false,
    );
    expect(
      validShelf(name: 'Fiction', kind: 'collection', rules: smart),
      false,
    );
    expect(const ShelfRules(formats: ['pdf', 'pdf']).valid, false);
    expect(const ShelfRules(minHours: 2, maxHours: 1).valid, false);
    expect(validShelfOrder(['x', 'x']), false);
    expect(validBookChange([], []), false);
    expect(validLabel('River\nGate'), false);
  });
}
