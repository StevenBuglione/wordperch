import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/domain/reading_question.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/reader/ask_controller.dart';
import 'package:wordperch_playground/reader/chat/chats.dart';
import 'package:wordperch_playground/reader/chat/composer.dart';
import 'package:wordperch_playground/reader/chat/parked_question.dart';
import 'package:wordperch_playground/reader/chat/passage_deck.dart';
import 'package:wordperch_playground/reader/chat/phone_passage.dart';
import 'package:wordperch_playground/reader/chat/reader_pane.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/ui/editor/manuscript_view.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'reader_models_test.dart' show models, ok;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const question = 'Why does the map matter?';
const quote =
    'Only the river had changed. It was wider now, and the little bridge had gone.';
const citation = 'Cited passage, The River Gate · Chapter 1';

Rect quoteBounds(WidgetTester t) {
  final state = t
      .stateList<EditableTextState>(
        find.descendant(
          of: find.byType(PageBody),
          matching: find.byType(EditableText),
        ),
      )
      .firstWhere((s) => s.widget.controller.text.contains(quote));
  final start = state.widget.controller.text.indexOf(quote);
  final edit = state.renderEditable;
  final boxes = edit.getBoxesForSelection(
    TextSelection(baseOffset: start, extentOffset: start + quote.length),
  );
  return Rect.fromPoints(
    edit.localToGlobal(Offset(0, boxes.first.top)),
    edit.localToGlobal(Offset(edit.size.width, boxes.last.bottom)),
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final name in ['Inter', 'Newsreader']) {
      await (FontLoader(
        name,
      )..addFont(rootBundle.load('assets/${name.toLowerCase()}.ttf'))).load();
    }
  });

  test('A question trims only the ends and never splits a surrogate pair', () {
    const text = '  🗺  key  ';
    expect(selectedWords(text, (start: 0, end: text.length)), (
      start: 2,
      end: 9,
    ));
    expect(selectedWords(text, (start: 3, end: 8)), isNull);
    expect(selectedWords(text, (start: 0, end: 2)), isNull);
  });

  for (final paging in [false, true]) {
    testWidgets(
      'The passage stays above Ask through a cancelled pull and a save, paged $paging',
      (t) async {
        await openPhone(t);
        await click(t, 'Continue reading');
        final body = t.widget<PageBody>(find.byType(PageBody));
        final r = body.reader;
        if (paging) {
          r.look.set('layout', 'pages');
          await t.pumpAndSettle();
        }
        expect(r.look.paged, paging);
        if (!paging) {
          final initial = quoteBounds(t);
          await t.timedDragFrom(
            const Offset(200, 590),
            const Offset(0, -131),
            const Duration(milliseconds: 950),
          );
          await t.pumpAndSettle();
          expect(quoteBounds(t).top, lessThan(initial.top - 50));
        }
        final before = quoteBounds(t);
        final saved = (r.href, r.offset);
        final start = r.text.indexOf(quote);
        body.ask!(quote, true, (start: start, end: start + quote.length));
        await t.pumpAndSettle();
        final header = find.byType(PhoneAskHeader);
        final raised = quoteBounds(t);
        expect(before.bottom, greaterThan(t.getTopLeft(header).dy));
        expect(
          raised.top,
          greaterThanOrEqualTo(t.getTopLeft(find.byType(PageBody)).dy),
        );
        expect(raised.bottom, lessThan(t.getTopLeft(header).dy - 12));
        final hand = await t.startGesture(t.getCenter(header));
        await hand.moveBy(const Offset(0, 30));
        await hand.moveBy(const Offset(0, 66));
        await t.pump();
        expect(quoteBounds(t).top, greaterThan(raised.top));
        await hand.cancel();
        await t.pumpAndSettle();
        expect(quoteBounds(t), raised);
        await t.enterText(find.byType(TextField).last, question);
        t.view.viewInsets = const FakeViewPadding(bottom: 336);
        await t.pumpAndSettle();
        expect(button('Send').hitTestable(), findsOneWidget);
        expect(quoteBounds(t), raised);
        t.view.resetViewInsets();
        await t.pumpAndSettle();
        await t.tap(find.byTooltip('New note'));
        await t.pumpAndSettle();
        const thought = 'Where was the bridge?';
        if (paging) {
          await t.enterText(
            find
                .descendant(
                  of: find.byType(AnnotationEditor),
                  matching: find.byType(TextField),
                )
                .last,
            thought,
          );
        } else {
          final buffer = t
              .widget<ManuscriptView>(find.byType(ManuscriptView))
              .buffer;
          await buffer.replacePlain(thought, thought.length);
        }
        await t.pumpAndSettle();
        await t.tap(find.widgetWithText(TextButton, 'Save'));
        await t.pumpAndSettle();
        expect(find.text(question), findsOneWidget);
        expect(quoteBounds(t), raised);
        await t.tap(
          find.descendant(of: header, matching: find.byTooltip('Close')),
        );
        await t.pumpAndSettle();
        expect(find.widgetWithText(TextButton, 'Open'), findsOneWidget);
        expect(quoteBounds(t), before);
        expect((r.href, r.offset), saved);
        await t.pumpWidget(const SizedBox.shrink());
      },
      semanticsEnabled: paging,
    );
  }

  testWidgets(
    'Asking about words within a longer highlight keeps its existing note intact',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final body = t.widget<PageBody>(find.byType(PageBody));
      final r = body.reader;
      const part = 'tide lines';
      final start = r.text.indexOf(part);
      final range = (start: start, end: start + part.length);
      expect(r.markup?.overlap(range.start, range.end)?.quote, isNot(part));
      expect(r.markup?.overlap(range.start, range.end), isNotNull);
      body.ask!(part, false, range);
      await t.pumpAndSettle();
      expect(find.text('Ask about this passage'), findsOneWidget);
      expect(find.text('“$part”'), findsOneWidget);
      await t.tap(find.byTooltip('New note'));
      await t.pumpAndSettle();
      final editor = t.widget<AnnotationEditor>(find.byType(AnnotationEditor));
      expect(editor.original, isNull);
      expect(editor.passage?.start, range.start);
      expect(editor.passage?.end, range.end);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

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

  test(
    'A parked question belongs to the same private reader, API and book',
    () {
      final api = fixture();
      final other = fixture();
      final display = fixture(tv: true);
      for (final client in [api, other, display]) {
        addTearDown(client.close);
      }
      LibrarySession session(
        Api client, {
        String id = 'a',
        bool allowed = true,
        bool offline = false,
      }) {
        final s = LibrarySession(
          Access(client, browser: false),
          ReaderIdentity.fromJson({
            'id': id,
            'name': id,
            'role': 'reader',
            'permissions': {'intelligence': allowed},
          }),
          offline: offline,
        );
        addTearDown(s.dispose);
        return s;
      }

      ParkedQuestion park(Api client) {
        final controller = AskController(Conversations(client, 'a'));
        addTearDown(controller.dispose);
        return ParkedQuestion(
          controller,
          'book',
          const ReadingQuestion(),
          null,
          false,
        );
      }

      final parked = park(api);
      expect(parked.belongsTo(session(api), 'book'), isTrue);
      expect(parked.belongsTo(session(api), 'another'), isFalse);
      expect(parked.belongsTo(session(other), 'book'), isFalse);
      expect(parked.belongsTo(session(api, id: 'b'), 'book'), isFalse);
      expect(parked.belongsTo(session(api, allowed: false), 'book'), isFalse);
      expect(parked.belongsTo(session(api, offline: true), 'book'), isFalse);
      expect(park(display).belongsTo(session(display), 'book'), isFalse);
    },
  );

  testWidgets(
    'Add note expands the selected passage in place and preserves the draft',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final body = t.widget<PageBody>(find.byType(PageBody));
      final start = body.reader.text.indexOf(quote);
      body.ask!(quote, true, (start: start, end: start + quote.length));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).last, question);
      await click(t, 'Selected passage');
      expect(find.byType(BottomSheet), findsNothing);
      expect(button('Selected passage'), findsNothing);
      await click(t, 'Back');
      expect(
        t.widget<ChatComposer>(find.byType(ChatComposer)).controller.draft.text,
        question,
      );
      await click(t, 'Selected passage');
      final source = t.getTopLeft(find.byType(PassageDeck<PassageChoice>)).dy;
      expect(source, inExclusiveRange(100, 820));
      await t.tap(button('Add note').hitTestable());
      await t.pump();
      await t.pump();
      final editor = find.byType(AnnotationEditor);
      expect(t.getTopLeft(editor).dy, closeTo(source, 1));
      await t.pump(const Duration(milliseconds: 115));
      expect(t.getTopLeft(editor).dy, inExclusiveRange(0, source));
      await t.pumpAndSettle();
      expect(t.getTopLeft(editor).dy, 0);
      expect(find.text(quote), findsWidgets);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(editor, findsNothing);
      final chat = t.widget<ChatComposer>(find.byType(ChatComposer));
      expect(chat.controller.draft.text, question);
      expect(chat.controller.origin?.quote, quote);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Docking Listen keeps a passage draft and its answer in the same book',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final body = t.widget<PageBody>(find.byType(PageBody));
      final r = body.reader;
      final start = r.text.indexOf(quote);
      body.ask!(quote, true, (start: start, end: start + quote.length));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).last, question);
      AskController controller() =>
          t.widget<ChatComposer>(find.byType(ChatComposer)).controller;
      final original = controller();
      final answers = original.messages.length;
      expect(answers, greaterThan(0));
      await t.tap(find.byTooltip('Minimize'));
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await t.tap(button('Listen').hitTestable().first);
      await t.pump();
      await t.pump(const Duration(milliseconds: 140));
      final bar = find.byType(PhoneQuestionBar);
      expect(bar, findsNothing);
      await t.pumpAndSettle();
      expect(bar, findsOneWidget);
      for (var i = 0; i < 2; i++) {
        await click(t, 'Minimize');
        expect(find.byType(ChatComposer, skipOffstage: false), findsNothing);
        expect(bar, findsNothing);
        await click(t, 'Continue listening');
        expect(t.widget<ListenView>(find.byType(ListenView)).reader, same(r));
        expect(bar, findsOneWidget);
        await t.tap(
          find.descendant(of: bar, matching: find.byType(TextButton)),
        );
        await t.pumpAndSettle();
        expect(controller(), same(original));
        expect(controller().messages, hasLength(answers));
        expect(controller().draft.text, question);
        expect(controller().origin?.quote, quote);
        await click(t, 'Selected passage');
        expect(button('Add note').hitTestable(), findsOneWidget);
        await click(t, 'Back');
        await t.tap(find.byTooltip('Minimize'));
        await t.pumpAndSettle();
      }
      await t.tap(find.descendant(of: bar, matching: button('Close')));
      await t.pumpAndSettle();
      await click(t, 'Minimize');
      await click(t, 'Continue listening');
      expect(bar, findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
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
            lessThanOrEqualTo(146),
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
        final surfaces = find.ancestor(
          of: find.byType(ChatComposer),
          matching: find.byType(Material),
        );
        expect(
          t.widgetList<Material>(surfaces).map((surface) => surface.color),
          contains(phoneCanvas),
        );
        expect(Tones.of(t.element(find.byType(ChatComposer))), Tones.phoneDark);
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
