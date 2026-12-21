import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/reading_question.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chat/reader_pane.dart';
import 'package:wordperch_playground/reader/page_body.dart';

import 'library_test.dart' show click;
import 'reader_chats_test.dart' show saved;
import 'reader_models_test.dart' show models, ok;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values) {
    testWidgets(
      'Reader Ask and Explain keep one page and one conversation ${d.name}',
      (t) async {
        addTearDown(t.view.reset);
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        final writes = <Json>[];
        final messages = <Json>[];
        final catalog = models();
        catalog['defaults'] = {
          'ask': {'account': 'desk', 'model': 'old1'},
          'explain': {'account': 'desk', 'model': 'old2'},
        };
        final chat = {...saved, 'mode': 'explain'};
        final api = fixture(
          tv: d.couch,
          intercept: (r) async {
            final path = r.url.path;
            if (!path.contains('/ai/')) return null;
            if (path.endsWith('/tasks')) return http.Response('', 404);
            if (path.endsWith('/models')) return ok(catalog);
            if (r.method == 'POST') writes.add(jsonDecode(r.body) as Json);
            if (path.endsWith('/threads')) {
              return r.method == 'POST' ? ok(chat) : ok({'threads': <Json>[]});
            }
            if (path.endsWith('/ferry/messages')) {
              final row = {
                'id': 'm${writes.length}',
                'role': 'reader',
                'parts': [
                  {'type': 'text', 'text': writes.last['text']},
                ],
                'context': writes.last['context'],
              };
              messages.add(row);
              return http.Response.bytes(
                utf8.encode(jsonEncode({'thread': chat, 'message': row})),
                200,
              );
            }
            if (path.endsWith('/ferry')) {
              return http.Response.bytes(
                utf8.encode(jsonEncode({'thread': chat, 'messages': messages})),
                200,
              );
            }
            throw StateError('unexpected $path');
          },
        );
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        await click(t, 'Continue reading');
        final page = t.state(find.byType(PageBody));
        if (d.couch) {
          await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
          await t.pumpAndSettle();
        } else {
          await click(t, 'Reading mode');
        }
        await click(t, d.couch ? 'Ask about this page' : 'Ask');
        expect(writes, isEmpty);
        if (d.couch) {
          expect(find.byTooltip('Minimize'), findsNothing);
          await click(t, 'Back to reading');
          expect(t.state(find.byType(PageBody)), same(page));
        } else {
          Future<void> tool(String name) async {
            await t.tap(find.byTooltip(name));
            await t.pumpAndSettle();
          }

          await t.enterText(find.byType(TextField).last, 'Still working');
          await t.pumpAndSettle();
          t.view.viewInsets = FakeViewPadding(bottom: d.short ? 278 : 300);
          await t.pumpAndSettle();
          expect(find.text('Still working'), findsOneWidget);
          t.view.resetViewInsets();
          await t.pumpAndSettle();
          if (d == Display.phone) {
            final start = t.getCenter(find.byTooltip('Minimize'));
            final gesture = await t.startGesture(start);
            await gesture.moveBy(const Offset(0, 34));
            await gesture.moveBy(const Offset(0, 108));
            await t.pump();
            expect(
              t.getCenter(find.byTooltip('Minimize')).dy,
              greaterThan(start.dy + 90),
            );
            await gesture.cancel();
            await t.pumpAndSettle();
            expect(t.getCenter(find.byTooltip('Minimize')), start);
            await t.drag(find.byTooltip('Minimize'), const Offset(0, -151));
            await t.pumpAndSettle();
            expect(find.byTooltip('Back to reading'), findsOneWidget);
            await t.drag(
              find.byTooltip('Back to reading'),
              const Offset(0, 151),
            );
            await t.pumpAndSettle();
            await t.drag(find.byTooltip('Minimize'), const Offset(0, 145));
            await t.pumpAndSettle();
          } else {
            await tool('Minimize');
          }
          expect(find.text('Still working'), findsNothing);
          await t.tap(find.widgetWithText(TextButton, 'Open'));
          await t.pumpAndSettle();
          expect(find.text('Still working'), findsOneWidget);
          t.view.physicalSize = d.w < 840
              ? const Size(1194, 834)
              : const Size(402, 874);
          await t.pumpAndSettle();
          expect(find.text('Still working'), findsOneWidget);
          await tool('Open full screen');
          expect(find.text('Still working'), findsOneWidget);
          await tool('Back to reading');
          expect(writes, isEmpty);
          t.view.physicalSize = Size(d.w, d.h);
          await t.pumpAndSettle();
          expect(t.state(find.byType(PageBody)), same(page));
          final host = t.state<ReaderAskHostState>(find.byType(ReaderAskHost));
          host.open(
            const ReadingQuestion(
              chapter: 2,
              quote: 'A book lies open',
              explain: true,
            ),
          );
          await t.pumpAndSettle();
          expect(writes, hasLength(2));
          expect(writes.first['mode'], 'explain');
          expect(writes.first['choice'], {'account': 'desk', 'model': 'old2'});
          expect(writes.last['text'], 'Explain this passage');
          expect((writes.last['context'] as List).last, {
            'kind': 'selection',
            'book': 'test',
            'label': 'Selected passage',
            'quote': 'A book lies open',
            'upToChapter': 2,
          });
          expect(find.text('“A book lies open”'), findsOneWidget);
          expect(writes.first.toString(), isNot(contains('lies open')));
          await tool('Open full screen');
          await t.enterText(find.byType(TextField).last, 'Tell me more');
          await t.pumpAndSettle();
          await t.testTextInput.receiveAction(TextInputAction.send);
          await t.pumpAndSettle();
          expect(writes, hasLength(3));
          expect(
            (writes.last['context'] as List)
                .cast<Map<String, dynamic>>()
                .single['kind'],
            'book',
          );
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
          expect(
            d.couch ? find.text('Select for controls') : button('Reading mode'),
            findsOneWidget,
          );
          expect(t.state(find.byType(PageBody)), same(page));
          if (d == Display.phone) {
            final body = t.widget<PageBody>(find.byType(PageBody));
            final position = body.reader.href;
            const passage = 'book lies open';
            final start = body.reader.text.indexOf(passage);
            expect(start, isNonNegative);
            body.ask!(passage, false, (
              start: start,
              end: start + passage.length,
            ));
            await t.pumpAndSettle();
            await click(t, 'Selected passage');
            expect(button('Talk about this passage'), findsNothing);
            await click(t, 'Add note');
            final annotation = t
                .widget<AnnotationEditor>(find.byType(AnnotationEditor))
                .passage!;
            expect(annotation.href, position);
            expect(
              annotation.text.substring(annotation.start, annotation.end),
              passage,
            );
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
            expect(button('Selected passage'), findsOneWidget);
            final savedText = body.reader.text;
            body.reader.text = 'Chapter changed';
            await click(t, 'Selected passage');
            await click(t, 'Add note');
            expect(find.byType(AnnotationEditor), findsNothing);
            body.reader.text = savedText;
            await tool('Close');
            expect(t.state(find.byType(PageBody)), same(page));
            expect(body.reader.href, position);
            expect(writes, hasLength(3));
          }
        }
        await t.pumpWidget(const SizedBox.shrink());
        await t.pumpAndSettle();
      },
    );
  }
}
