import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/word_lookup.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  test('only one canonical word can be sent', () {
    expect(PickedWord.from('a lamp', (start: 0, end: 6)), isNull);
    expect(PickedWord.from('a lamp', (start: 3, end: 5))!.range, (
      start: 2,
      end: 6,
    ));
    expect(PickedWord.from('a lamp', (start: 3, end: 9)), isNull);
    expect(
      PickedWord.from('a lamp', (start: 2, end: 6))!.savedBody(null),
      '#word',
    );
    expect(wordLanguages.length, 15);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} word lookup and translation routing', (t) async {
      final requests = <Json>[];
      Json? saved;
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              if (r.method != 'POST') return null;
              if (r.url.path.endsWith('/word')) {
                final input = jsonDecode(r.body) as Json;
                requests.add(input);
                return http.Response(
                  jsonEncode(
                    input.containsKey('translateTo')
                        ? {
                            'translation': 'libro',
                            'sentenceTranslation': 'Un libro abierto.',
                          }
                        : {
                            'definition': 'A written work.',
                            'definedBy': 'dictionary',
                            'partOfSpeech': 'noun',
                            'count': 4,
                            'upTo': 1,
                            'firstChapter': 1,
                            'moments': [
                              {
                                'href': 'a',
                                'quote': 'A book lies open',
                                'chapter': 1,
                                'start': 0,
                              },
                            ],
                          },
                  ),
                  200,
                );
              }
              if (r.url.path.endsWith('/notes')) {
                saved = jsonDecode(r.body) as Json;
                return http.Response(
                  jsonEncode({...saved!, 'bookId': 'test'}),
                  201,
                );
              }
              return null;
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      final text = t.widget<SelectableText>(find.byType(SelectableText).first);
      text.onSelectionChanged!(
        const TextSelection(baseOffset: 2, extentOffset: 6),
        SelectionChangedCause.longPress,
      );
      await t.pumpAndSettle();
      expect(requests, isEmpty);
      if (d.couch) {
        expect(button('Look up'), findsNothing);
      } else {
        await click(t, 'Look up');
        expect(requests.single['location'], {
          'edition': 'e',
          'href': 'a',
          'start': 2,
          'end': 6,
        });
        expect(find.text('Server dictionary'), findsOneWidget);
        Future<void> pick(String label) async {
          await t.ensureVisible(find.text(label).first);
          await t.pumpAndSettle();
          await t.tap(find.text(label).first);
          await t.pumpAndSettle();
        }

        await pick('Mentions');
        expect(find.text('A book lies open'), findsOneWidget);
        await pick('Translate');
        expect(requests, hasLength(1));
        await pick('Spanish');
        expect(find.text('libro'), findsOneWidget);
        expect(requests.last['translateTo'], 'es');
        expect(requests.last['define'], false);
        expect(
          requests.last['operationId'],
          isNot(requests.first['operationId']),
        );
        await pick('Define');
        await click(t, 'Save word');
        expect(saved?['quote'], 'book');
        expect(saved?['body'], '(noun) A written work. #word');
      }
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
}
