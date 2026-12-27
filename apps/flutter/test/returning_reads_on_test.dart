import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/returning/home_card.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';

import 'support/evening.dart';
import 'support/handset.dart';
import 'support/phone_tour.dart';
import 'support/voice.dart';

const _connected = {
  'type': 'connected',
  'numbered': true,
  'live': true,
  'purpose': 'catchUp',
  'speaksFirst': true,
};

void _reads(Socket line, Json place) => line.say({
  'type': 'ended',
  'reason': 'reading',
  'seconds': 60,
  'place': {
    'href': place['href'] as Object,
    'offset': place['offset'] as Object,
  },
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a yes in the book goes to the place and reads aloud', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.talk();
      final reader = evening.reader;
      expect(evening.reads, isFalse);
      final next = reader.edition.chapters[reader.section + 1];
      _reads(evening.lines.last, {'href': next, 'offset': 12});
      await evening.tour.settle(60);
      expect(find.byType(LiveStage), findsNothing);
      expect(reader.edition.chapters[reader.section], next);
      expect(evening.reads, isTrue);
    });
  });

  testWidgets('a yes on Home opens the book at the place and reads aloud', (
    tester,
  ) async {
    const speech = MethodChannel('wordperch/speech');
    final messages = tester.binding.defaultBinaryMessenger;
    messages.setMockMethodCallHandler(speech, (_) async => null);
    addTearDown(() => messages.setMockMethodCallHandler(speech, null));
    Handset(tester);
    final lines = <Socket>[];
    await PhoneTour.run(
      tester,
      screen: phone,
      state: 'returning',
      replies: {
        'me/voice': {
          'account': 'Simulated',
          'available': true,
          'purposes': ['catchUp'],
        },
      },
      around: (app, _) => VoiceScope(
        (agent, deeds, audio) => Conversation(
          () async {
            lines.add(Socket());
            return lines.last;
          },
          audio,
          agent,
          deeds: deeds,
          now: () => tester.binding.clock.now().millisecondsSinceEpoch,
        ),
        child: app,
      ),
      (tour) async {
        await tour.settle(30);
        await tester.scrollUntilVisible(find.byType(ReturnCard), 200);
        await Scrollable.ensureVisible(
          tester.element(find.byType(ReturnCard)),
          alignment: .5,
        );
        await tour.settle(20);
        await tour.tap('Talk me back in');
        await tour.settle(12);
        lines.last.say(_connected);
        await tour.settle(12);
        final place = tour.library.returns!.home['stopped'] as Json;
        _reads(lines.last, place);
        await tour.settle(90);
        expect(find.byType(LiveStage), findsNothing);
        expect(find.byType(ReadingPage), findsOneWidget);
        final reader = tester
            .widget<ListenView>(find.byType(ListenView))
            .reader;
        expect(reader.edition.chapters[reader.section], place['href']);
        expect(reader.offset, place['offset']);
        expect(reader.narrating?.call(), isTrue);
      },
    );
  });
}
