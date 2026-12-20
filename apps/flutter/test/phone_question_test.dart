import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/domain/reading_question.dart';
import 'package:wordperch_playground/reader/ask_controller.dart';
import 'package:wordperch_playground/reader/chat/chats.dart';
import 'package:wordperch_playground/reader/chat/composer.dart';
import 'package:wordperch_playground/reader/chat/phone_passage.dart';
import 'package:wordperch_playground/reader/chat/reader_pane.dart';
import 'package:wordperch_playground/reader/page_body.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'reader_models_test.dart' show models, ok;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const question = 'Why does the map matter?';
const quote =
    'Only the river had changed. It was wider now, and the little bridge had gone.';
const citation = 'Cited passage, The River Gate · Chapter 1';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final name in ['Inter', 'Newsreader']) {
      await (FontLoader(
        name,
      )..addFont(rootBundle.load('assets/${name.toLowerCase()}.ttf'))).load();
    }
  });

  test(
    'Removing a book before a first question removes the quote and all book metadata from both requests',
    () async {
      final writes = <Json>[];
      final chat = {'id': 'new', 'mode': 'ask', 'title': 'New'};
      final api = fixture(
        intercept: (req) async {
          final path = req.url.path;
          if (!path.contains('/ai/')) return null;
          if (path.endsWith('/models')) return ok(models());
          if (req.method == 'POST') writes.add(jsonDecode(req.body) as Json);
          if (path.endsWith('/threads')) return ok(chat);
          if (path.endsWith('/messages')) return ok({'thread': chat});
          return ok({'thread': chat, 'messages': <Json>[]});
        },
      );
      addTearDown(api.close);
      final controller = AskController(
        Conversations(api, 'r'),
        origin: const ReadingQuestion(quote: quote, chapter: 1),
      );
      addTearDown(controller.dispose);
      controller.reset(
        CatalogBook.fromJson({
          'id': 'book-private',
          'title': 'Private title',
          'library': 'l',
        }),
      );
      await controller.refreshModels();
      controller.draft.text = question;
      controller.removeBook();
      expect(controller.bookContext, isNull);
      expect(controller.selection, isNull);
      controller.restoreBook();
      expect(controller.selection?['quote'], quote);
      controller.removeBook();
      await controller.send(consent: () async => true);
      expect(controller.error, isNull);
      expect(writes, hasLength(2));
      expect(writes.last['context'], isEmpty);
      expect(writes.last['text'], question);
      for (final value in [
        quote,
        'book-private',
        'Private title',
        'upToChapter',
      ]) {
        expect(jsonEncode(writes), isNot(contains(value)));
      }
    },
  );

  testWidgets(
    'A portrait tablet draft keeps its own passage through resize and minimization',
    (t) async {
      await openPhone(t);
      t.view.physicalSize = const Size(800, 1280);
      t.view.padding = const FakeViewPadding(top: 26, bottom: 24);
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      final page = find.byType(PageBody);
      final body = t.widget<PageBody>(page);
      final r = body.reader;
      final start = r.text.indexOf(quote);
      expect(start, greaterThanOrEqualTo(0));
      final range = (start: start, end: start + quote.length);
      final host = t.state<ReaderAskHostState>(find.byType(ReaderAskHost));
      body.ask!(quote, true, range);
      await t.pumpAndSettle();
      final href = r.href;
      final text = r.text;
      expect(
        PhoneQuestionSlot.passageOf(t.element(page), 'other', text),
        isNull,
      );
      expect(
        PhoneQuestionSlot.passageOf(t.element(page), href, 'changed'),
        isNull,
      );
      await t.enterText(find.byType(TextField).last, question);
      t.view.viewInsets = const FakeViewPadding(bottom: 430);
      for (final width in [799.0, 640.0, 800.0]) {
        t.view.physicalSize = Size(width, 1280);
        await t.pumpAndSettle();
        expect(PhoneQuestionSlot.passageOf(t.element(page), href, text), range);
        expect(button('Send').hitTestable(), findsOneWidget);
        expect(t.getBottomRight(button('Send')).dy, lessThanOrEqualTo(850));
        expect(t.takeException(), isNull);
      }
      t.view.viewInsets = const FakeViewPadding();
      host.minimize();
      await t.pumpAndSettle();
      expect(PhoneQuestionSlot.passageOf(t.element(page), href, text), range);
      host.restore();
      await t.pumpAndSettle();
      expect(find.text(question), findsOneWidget);
      host.close();
      await t.pumpAndSettle();
      expect(PhoneQuestionSlot.passageOf(t.element(page), href, text), isNull);
    },
  );

  testWidgets(
    'Rotating a draft into a side pane keeps the source, position and keyboard target',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      final saved = (r.href, r.offset);
      final host = t.state<ReaderAskHostState>(find.byType(ReaderAskHost));
      host.open(const ReadingQuestion(quote: quote, chapter: 1, explain: true));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).last, question);
      t.view.physicalSize = const Size(874, 402);
      t.view.padding = const FakeViewPadding(left: 54, right: 54, bottom: 21);
      await t.pumpAndSettle();
      expect(button(citation), findsOneWidget);
      expect(
        t.getRect(find.byType(PageBody)).right,
        lessThanOrEqualTo(t.getRect(find.byType(PhoneAskHeader)).left),
      );
      t.view.viewInsets = const FakeViewPadding(bottom: 226);
      await t.pumpAndSettle();
      expect(button('Send').hitTestable(), findsOneWidget);
      expect(t.getBottomRight(button('Send')).dy, lessThanOrEqualTo(176));
      t.view.resetViewInsets();
      await t.pumpAndSettle();
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      final reopen = find.widgetWithText(TextButton, 'Open');
      expect(reopen.hitTestable(), findsOneWidget);
      expect(t.getRect(find.byType(PageBody)).right, greaterThan(600));
      await t.tap(reopen);
      await t.pumpAndSettle();
      expect(find.text(question), findsOneWidget);
      expect((r.href, r.offset), saved);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  for (final scale in [1.0, 2.0]) {
    testWidgets(
      'A follow-up survives expansion, source inspection and the keyboard at $scale',
      (t) async {
        await openPhone(t);
        await click(t, 'Continue reading');
        final r = t.widget<PageBody>(find.byType(PageBody)).reader;
        final saved = (r.href, r.offset);
        final host = t.state<ReaderAskHostState>(find.byType(ReaderAskHost));
        host.open(
          const ReadingQuestion(quote: quote, chapter: 1, explain: true),
        );
        await t.pumpAndSettle();
        t.platformDispatcher.textScaleFactorTestValue = scale;
        addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
        await t.pumpAndSettle();
        expect(button(citation), findsOneWidget);
        expect(find.text('Up to Chapter 1'), findsOneWidget);
        if (scale == 1) {
          expect(
            t.getSize(find.byType(ChatComposer)).height,
            lessThanOrEqualTo(58),
          );
          expect(t.getSize(button(citation)).height, greaterThanOrEqualTo(44));
        }
        await t.enterText(find.byType(TextField).last, question);
        final editor = t.widget<EditableText>(find.byType(EditableText).last);
        const range = TextSelection(baseOffset: 4, extentOffset: 8);
        editor.controller.selection = range;
        t.view.viewInsets = const FakeViewPadding(bottom: 336);
        await t.pumpAndSettle();
        expect(button('Send').hitTestable(), findsOneWidget);
        expect(
          t.getBottomRight(button('Send')).dy,
          lessThanOrEqualTo(874 - 336),
        );
        await t.tap(find.byTooltip('Open full screen'));
        await t.pumpAndSettle();
        expect(editor.controller.selection, range);
        expect(find.byTooltip('Back to reading'), findsOneWidget);
        t.view.resetViewInsets();
        await t.pumpAndSettle();
        await t.ensureVisible(button(citation));
        await t.pumpAndSettle();
        await click(t, citation);
        expect(find.text(quote), findsOneWidget);
        expect(button('Add note'), findsNothing);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(find.text(question), findsOneWidget);
        expect(
          t.widget<EditableText>(find.byType(EditableText).last).controller,
          same(editor.controller),
        );
        await t.tap(find.byTooltip('Smaller'));
        await t.pumpAndSettle();
        await t.drag(find.byType(PhoneAskHeader), const Offset(0, 154));
        await t.pumpAndSettle();
        expect(find.text(question), findsNothing);
        expect(button('Close book').hitTestable(), findsOneWidget);
        await t.tap(find.widgetWithText(TextButton, 'Open'));
        await t.pumpAndSettle();
        expect(find.text(question), findsOneWidget);
        expect((r.href, r.offset), saved);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  testWidgets(
    'A cancelled history swipe stays over navigation and keeps the question',
    (t) async {
      await openPhone(t);
      await click(t, 'Ask');
      await t.enterText(find.byType(TextField).last, question);
      await t.pumpAndSettle();
      await click(t, 'Chats');
      final drawer = find.byType(Chats);
      final area = t.getRect(drawer);
      expect(area.bottom, greaterThanOrEqualTo(840));
      expect(area.top, greaterThanOrEqualTo(54));
      expect(find.text('Reading a map'), findsOneWidget);
      final swipe = await t.startGesture(
        area.centerRight - const Offset(12, 0),
      );
      await swipe.moveBy(const Offset(-33, 0));
      await swipe.moveBy(Offset(-area.width * .65, 0));
      await t.pump();
      expect(t.getRect(drawer).left, lessThan(-area.width * .5));
      await swipe.cancel();
      await t.pumpAndSettle();
      expect(t.getRect(drawer), area);
      await click(t, 'Close');
      expect(find.text(question), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Tapping the book parks a follow-up and tapping Ask recovers it',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      await click(t, 'Reading mode');
      await click(t, 'Ask');
      await t.enterText(find.byType(TextField).last, question);
      await t.pumpAndSettle();
      await t.tapAt(const Offset(160, 130));
      await t.pumpAndSettle();
      expect(find.byType(PhoneQuestionBar), findsOneWidget);
      expect(find.text(question), findsNothing);
      expect(button('Close book').hitTestable(), findsOneWidget);
      if (button('Ask').hitTestable().evaluate().isEmpty) {
        await t.tapAt(t.getCenter(find.byType(PageBody)));
        await t.pump(const Duration(milliseconds: 370));
        await t.pumpAndSettle();
      }
      await click(t, 'Ask');
      expect(find.text(question), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('A label alone never presents a source action', (t) async {
    await t.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: PhoneAttribution('Chapter 1', null)),
      ),
    );
    expect(find.text('Chapter 1'), findsOneWidget);
    expect(button('Cited passage, Chapter 1'), findsNothing);
    expect(find.byType(GestureDetector), findsNothing);
  });
}
