import 'dart:convert';

import 'package:appflowy_editor/appflowy_editor.dart' show AppFlowyEditor;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/domain/study_entry.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/notebook_index.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'library_test.dart' show click;
import 'queue_fixture.dart';
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

const entry = <String, dynamic>{
  'id': 'n',
  'kind': 'note',
  'bookId': 'test',
  'href': 'a',
  'start': 3,
  'end': 9,
  'title': 'Chapter 1',
  'chapter': 1,
  'quote': 'The lantern by the quay.',
  'body': 'A good thought',
  'bookTitle': 'The Lantern',
  'createdAt': 1777777777,
  'revision': 1,
};
void main() {
  test(
    'offline edits keep the passage until sync, then refresh the reader index',
    () async {
      var code = 200;
      var pages = 0;
      var saved = {...entry};
      final api = fixture(
        intercept: (r) async {
          if (!r.url.path.endsWith('/notebook')) return null;
          pages++;
          return http.Response(
            jsonEncode({
              'notes': [saved],
            }),
            code,
          );
        },
      );
      addTearDown(api.close);
      final queue = NoteQueue(MemoryStore(), 'reader', () async => true, (
        op,
      ) async {
        saved = {
          ...saved,
          'body': op['body'],
          'revision': 2,
          'bookTitle': 'Updated title',
        };
        return saved;
      });
      addTearDown(queue.dispose);
      final notes = Annotations(api, 'reader')..queue = queue;
      final index = NotebookIndex(Notebook(notes));
      addTearDown(index.dispose);
      await index.load();
      code = 503;
      await queue.change('test', 'n', 'Edited offline', 1, 'A good thought');
      await Future<void>.delayed(Duration.zero);
      expect(index.visible.single['body'], 'Edited offline');
      expect(pages, 1);
      index.reset();
      await index.load();
      expect(index.error, isA<ApiFailure>());
      expect(index.visible.single['quote'], entry['quote']);
      expect(index.visible.single['body'], 'Edited offline');
      code = 200;
      await queue.send();
      await Future<void>.delayed(Duration.zero);
      expect(pages, 3);
      expect(index.error, isNull);
      expect(index.visible.single['bookTitle'], 'Updated title');
      expect(index.visible.single['revision'], 2);
      code = 403;
      index.reset();
      await index.load();
      expect(index.visible, isEmpty);
    },
  );

  test('study formats keep the stored marker and multi-paragraph question', () {
    for (final raw in [
      'A note #flashcard',
      'x\n\n#explanation',
      'A\n\nB\n\n#reflection',
      'First\n\nSecond\n\n---\n\nAnswer\n\n#flashcard',
      'One\n\n#recap',
      'No answer\n\n#flashcard',
    ]) {
      expect(StudyEntry.parse(raw).body, raw);
    }
    expect(
      StudyEntry.parse('A\n\nB\n\n#flashcard').format,
      EntryFormat.flashcard,
    );
    expect(StudyEntry.parse('x\n\n#flashcard').format, EntryFormat.note);
  });
  test(
    'search reaches cursor pages and handles ties, tags and review filters',
    () async {
      final api = Api(
        Uri.parse('https://example.test'),
        client: MockClient((r) async {
          final end = r.url.queryParameters['afterId'] == 'n';
          if (end) expect(r.url.queryParameters['before'], '1777777777');
          return http.Response(
            jsonEncode({
              'more': !end,
              'notes': end
                  ? [
                      {
                        ...entry,
                        'id': 'second',
                        'body': 'Lost #ship\n\nFound\n\n#flashcard',
                        'review': {'due': true, 'dueAt': 123, 'revision': 1},
                      },
                    ]
                  : [entry],
            }),
            200,
          );
        }),
      );
      final index = NotebookIndex(Notebook(Annotations(api, 'reader')));
      addTearDown(api.close);
      addTearDown(index.dispose);
      await index.load();
      expect(index.visible.length, 1);
      index.query('LANTERN #ship');
      await index.load(all: true);
      expect(index.visible.single['id'], 'second');
      index.query('');
      index.narrow(NoteFilter.due, 'test');
      expect(index.visible.single['id'], 'second');
      index.narrow(NoteFilter.highlight, null);
      expect(index.visible, isEmpty);
    },
  );
  for (final accessible in [true, false]) {
    for (final d in Display.values) {
      testWidgets(
        'Notebook ${accessible ? 'accessible' : 'AppFlowy'} editor and tools ${d.name}',
        (t) async {
          t.view.devicePixelRatio = 1;
          t.view.physicalSize = Size(d.w, d.h);
          addTearDown(t.view.reset);
          await t.pumpWidget(
            ReaderApplication(
              fixture(
                tv: d.couch,
                intercept: (r) async {
                  if (d.couch &&
                      r.url.path.endsWith('/progress') &&
                      r.method == 'PUT') {
                    return http.Response(
                      jsonEncode({
                        'saved': true,
                        'checkpoint': {'href': 'a', 'offset': 0, 'revision': 1},
                      }),
                      200,
                    );
                  }
                  return null;
                },
                entries: [
                  entry,
                  {
                    ...entry,
                    'id': 'y',
                    'title': 'Chapter 2',
                    'body': 'A second idea',
                  },
                ],
              ),
            ),
          );
          await t.pumpAndSettle();
          await click(t, 'Notebook');
          if (!d.short) {
            expect(find.text('Recent Notes'), findsOneWidget);
            expect(button('Edit note'), findsNothing);
          }
          await click(t, 'Chapter 1 The Lantern');
          if (d.couch) {
            expect(find.text('Select for controls'), findsOneWidget);
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
            expect(materialTooltip('Note options'), findsNothing);
            expect(find.text('A good thought'), findsWidgets);
          } else {
            if (d.w >= 845 && d.h >= 525) {
              await t.tap(materialTooltip('Hide notes'));
              await t.pumpAndSettle();
              expect(button('Chapter 2 The Lantern'), findsNothing);
              expect(button('Edit note'), findsOneWidget);
              await t.tap(materialTooltip('Show notes'));
              await t.pumpAndSettle();
              expect(button('Chapter 2 The Lantern'), findsOneWidget);
            }
            await click(t, 'Edit note');
            expect(materialTooltip('Note options'), findsOneWidget);
            if (d.split) {
              if (d.portraitTablet) {
                expect(button('Chapter 2 The Lantern'), findsNothing);
                await t.tap(materialTooltip('Show notes'));
                await t.pumpAndSettle();
                expect(button('Chapter 2 The Lantern'), findsOneWidget);
              }
              await t.tap(materialTooltip('Hide notes'));
              await t.pumpAndSettle();
              expect(button('Chapter 2 The Lantern'), findsNothing);
              await t.tap(materialTooltip('Show notes'));
              await t.pumpAndSettle();
              await click(t, 'Chapter 2 The Lantern');
              expect(materialTooltip('Note options'), findsOneWidget);
            }
            await t.tap(find.widgetWithText(Tab, 'Flashcard'));
            await t.pumpAndSettle();
            expect(find.text('Question'), findsOneWidget);
            if (!accessible) {
              expect(find.byType(AppFlowyEditor), findsOneWidget);
            }
            t.view.viewInsets = FakeViewPadding(bottom: d.short ? 237 : 308);
            await t.pumpAndSettle();
            expect(t.takeException(), isNull);
            t.view.resetViewInsets();
            await t.pumpAndSettle();
            await t.tap(materialTooltip('Close'));
            await t.pumpAndSettle();
            await t.tap(find.text('Discard'));
            await t.pumpAndSettle();
          }
          if (button('Back to notes').evaluate().isNotEmpty) {
            await click(t, 'Back to notes');
          }
          await t.tap(materialTooltip('Notebook tools'));
          await t.pumpAndSettle();
          expect(find.byType(GlassMenuReveal), findsOneWidget);
          if (d.couch) {
            await click(t, 'Display');
            expect(button('Back').hitTestable(), findsOneWidget);
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
            expect(find.byType(GlassMenuReveal), findsOneWidget);
          }
          await t.tap(find.text('Review cards'));
          await t.pumpAndSettle();
          expect(button('Done'), findsOneWidget);
          await click(t, 'Done');
          await t.pumpWidget(const SizedBox.shrink());
        },
        semanticsEnabled: accessible,
      );
    }
  }
}
