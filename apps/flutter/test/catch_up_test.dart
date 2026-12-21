import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/study_shortcuts.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'reader_chats_test.dart' show saved;
import 'reader_models_test.dart' show models, ok;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const _book = {
  'id': 'test',
  'title': 'The Lantern',
  'sectionHref': 'a',
  'library': 'Stories',
  'progressPercent': 31,
  'chapter': 1,
  'coverPath': 'books/test/cover',
};
const _note = {
  'id': 'a1',
  'kind': 'note',
  'revision': 2,
  'bookId': 'test',
  'bookTitle': 'The Lantern',
  'title': 'Chapter 1',
  'chapter': 'Chapter 1',
  'createdAt': 1,
  'href': 'a#14',
  'quote': 'Jory held the lantern.',
  'body': 'By the river\n\n#recap',
};

void main() {
  test('saved answers are revision-bound, placed, and from this book', () {
    expect(
      recentStudy('test', [
        _note,
        _note,
        {..._note, 'body': 'Earlier\n\n#explanation', 'id': 'b'},
      ]).map((n) => n.label),
      ['Saved recap', 'Saved explanation'],
    );
    for (final patch in [
      {'bookId': 'other'},
      {'revision': 0},
      {'body': '#recap'},
      {'href': 'a#-1'},
      {'kind': 'highlight'},
      {'quote': ''},
      {'placement': 'review'},
    ]) {
      expect(
        recentStudy('test', [
          {..._note, ...patch},
        ]),
        isEmpty,
      );
    }
    expect(savedTarget(_note), isNot(savedTarget({..._note, 'revision': 3})));
  });
  for (final d in Display.values) {
    testWidgets('Home restores a quiz question using Chats once ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final writes = <Json>[];
      final catalog = models();
      ((catalog['accounts'] as List)
                      .cast<Map<String, dynamic>>()
                      .first['models']
                  as List)
              .cast<Map<String, dynamic>>()
              .last['free'] =
          false;
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          final path = r.url.path;
          if (path.endsWith('/home')) {
            return ok(_home({'featured': _book}));
          }
          if (path.endsWith('/study')) {
            expect(jsonDecode(r.body), {
              'mode': 'progress',
              'resumeOnly': false,
            });
            return ok({
              'mode': 'progress',
              'record': {'pending': 1, 'total': 4},
            });
          }
          if (!path.contains('/ai/')) return null;
          if (path.endsWith('/tasks')) return http.Response('', 404);
          if (path.endsWith('/models')) return ok(catalog);
          if (r.method == 'POST') writes.add(jsonDecode(r.body) as Json);
          if (path.endsWith('/threads')) {
            return r.method == 'POST' ? ok(saved) : ok({'threads': <Json>[]});
          }
          if (path.endsWith('/ferry') || path.endsWith('/ferry/messages')) {
            return ok({'thread': saved, 'messages': <Json>[]});
          }
          throw StateError('unexpected $path');
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      expect(writes, isEmpty);
      expect(button('Quick quiz'), findsNothing);
      await click(t, d.couch ? 'Resume quiz  ·  2/4' : 'Resume quiz 2/4');
      expect(writes.length, 2);
      expect(writes.first['book'], 'test');
      expect(writes.last['text'], CatchUpAsk.resume.prompt);
      expect(
        (writes.last['context'] as List)
            .cast<Map<String, dynamic>>()
            .single['book'],
        'test',
      );
      await t.pumpAndSettle();
      expect(writes.length, 2);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
  for (final changed in [false, true]) {
    testWidgets(
      'saved entry is resolved from a fresh notebook, changed $changed',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(402, 874);
        addTearDown(t.view.reset);
        final api = fixture(
          ask: false,
          entries: [
            {..._note, 'revision': changed ? 3 : 2},
          ],
          intercept: (r) async {
            final path = r.url.path;
            if (path.endsWith('/home')) {
              return ok(
                _home({
                  'featured': _book,
                  'notes': [_note],
                }),
              );
            }
            if (path.endsWith('/study') ||
                path.contains('/intelligence/') ||
                path.contains('/ai/threads')) {
              fail('unexpected request $path');
            }
            return null;
          },
        );
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        expect(button('Recap'), findsNothing);
        await click(t, 'Saved recap');
        expect(
          find.text('That saved note changed or is no longer available.'),
          changed ? findsOneWidget : findsNothing,
        );
        expect(find.text('Practice'), changed ? findsNothing : findsOneWidget);
        expect(find.text('Explain'), findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}

Json _home(Json value) => {
  'readerName': 'Reader',
  'canRead': true,
  'books': <Json>[],
  'notes': <Json>[],
  ...value,
};
