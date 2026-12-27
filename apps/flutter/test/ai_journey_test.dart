import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/couch/talk.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/chat_preview/thinking/scripts.dart';

import 'support/phone_tour.dart';

typedef Moment = ({
  String name,
  ThinkingScript? script,
  int? until,
  String says,
});

const _shapes = {
  'phone': Size(402, 874),
  'phone-sideways': Size(874, 402),
  'tablet': Size(1024, 1366),
  'web': Size(1440, 900),
};

const _question = 'Who drew the second map?';
const _private = ThinkingScript(
  question: _question,
  items: [],
  answers: 2000,
  stops: 600,
  problem: (
    code: 'intelligence_book_private',
    text: 'This book is kept private from AI. Nothing was sent.',
  ),
  body: '',
);

final _moments = <Moment>[
  (
    name: 'slow',
    script: thinkingScripts['thinking'],
    until: 7600,
    says: 'Reading chapter 3',
  ),
  (
    name: 'answered',
    script: thinkingScripts['thinking'],
    until: null,
    says: 'Keep an eye on that empty corner.',
  ),
  (name: 'denied', script: _private, until: null, says: 'Nothing was sent'),
  (
    name: 'interrupted',
    script: thinkingScripts['stopped'],
    until: null,
    says: 'Stopped',
  ),
  (
    name: 'broken',
    script: thinkingScripts['failed'],
    until: null,
    says: 'The model didn’t answer.',
  ),
  (name: 'empty', script: null, until: null, says: 'Connect an AI account'),
];

Future<void> _photograph(PhoneTour tour, String name) async {
  final folder = Platform.environment['JOURNEY_PICTURES'];
  if (folder == null) return;
  await tour.loadPictures();
  await tour.photograph('$folder/$name.png');
}

Future<void> _pass(WidgetTester tester, int milliseconds) async {
  for (var at = 0; at < milliseconds; at += 50) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

Finder _words(String part) => find.textContaining(part, findRichText: true);

void main() {
  setUpAll(PhoneTour.loadFonts);

  void calm(WidgetTester tester) {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
  }

  Future<void> asking(
    WidgetTester tester,
    String shape,
    Moment moment, {
    double textScale = 1,
    String suffix = '',
  }) async {
    final server = ChatPreviewState();
    if (moment.script == null) server.change(connected: false);
    await PhoneTour.run(
      tester,
      screen: _shapes[shape]!,
      browser: shape == 'web',
      textScale: textScale,
      chats: server,
      (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final page = tester.widget<PageBody>(find.byType(PageBody));
        final ReadingSession reader = page.reader;
        final start = reader.text.indexOf('She had drawn');
        final end = reader.text.indexOf('\n', start);
        final place = (reader.href, reader.offset);
        if (moment.script case final script?) {
          server.replay = ThinkingReplay(script, until: moment.until);
        }
        page.ask!(reader.text.substring(start, end), true, (
          start: start,
          end: end,
        ));
        await _pass(tester, moment.until == null ? 24000 : 3000);
        expect(find.byType(ChatRoute), findsOneWidget);
        await _photograph(tour, '${moment.name}-$shape$suffix');
        expect(_words(moment.says), findsWidgets);
        server.replay = null;
        Future<void> back() async {
          if (shape == 'web') {
            await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          } else {
            await tester.binding.handlePopRoute();
          }
          await tour.settle(20);
        }

        if (moment.script == null) {
          expect(_words('answers need an AI account'), findsOneWidget);
          expect(
            tester.getSize(_words('Your own Claude plan')).width,
            greaterThan(textScale > 1 ? 250 : 150),
          );
          await back();
          expect(_words('answers need an AI account'), findsNothing);
          expect(find.byType(ChatRoute), findsOneWidget);
        }
        await back();
        expect(find.byType(ChatRoute), findsNothing);
        expect((reader.href, reader.offset), place);
        expect(reader.playing, isFalse);
        expect(reader.narrating?.call() ?? false, isFalse);
      },
    );
  }

  for (final shape in _shapes.keys) {
    for (final moment in _moments) {
      testWidgets('${moment.name} on $shape is told, and goes back', (
        tester,
      ) async {
        await asking(tester, shape, moment);
      });
    }
  }

  for (final moment in _moments) {
    testWidgets('${moment.name} fits twice the text without motion', (
      tester,
    ) async {
      calm(tester);
      await asking(tester, 'phone', moment, textScale: 2, suffix: '-large');
    });
  }

  for (final moment in _moments) {
    testWidgets('${moment.name} on a TV is told, and Back leaves', (
      tester,
    ) async {
      final server = ChatPreviewState();
      if (moment.script == null) server.change(connected: false);
      await PhoneTour.run(
        tester,
        tv: true,
        chats: server,
        screen: const Size(1920, 1080),
        edges: FakeViewPadding.zero,
        (tour) async {
          await tour.visit(['ask', tour.book.id]);
          await tour.settle(20);
          CouchTalkState page() =>
              tester.state<CouchTalkState>(find.byType(CouchTalk).last);
          if (moment.script case final script?) {
            server.replay = ThinkingReplay(script, until: moment.until);
            page().ask(_question);
          }
          await _pass(tester, moment.until == null ? 24000 : 3000);
          await _photograph(tour, '${moment.name}-tv');
          expect(_words(moment.says), findsWidgets);
          expect(FocusManager.instance.primaryFocus?.context, isNotNull);
          server.replay = null;
          await tester.binding.handlePopRoute();
          await tour.settle(20);
          expect(find.byType(CouchTalk), findsNothing);
        },
      );
    });
  }
}
