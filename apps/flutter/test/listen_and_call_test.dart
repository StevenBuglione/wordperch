import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/live/stage.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('starting Listen pauses the call resting in the corner', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      expect(await evening.heard(), isTrue);
      await evening.minimise();
      expect(await evening.heard(), isTrue, reason: 'a resting call listens');

      await evening.read(aloud: true);
      expect(evening.reads, isTrue);
      expect(evening.live.held, isTrue);
      expect(evening.handset.microphone, isNull);
      expect(await evening.heard(), isFalse);
      final played = evening.handset.sounds.length;
      evening.lines.last.incoming.add(words);
      await evening.tour.settle();
      expect(evening.handset.sounds, hasLength(played));
      expect(find.byType(LiveStage), findsOneWidget, reason: 'the call waits');
      await evening.photograph('listen-over-call');

      evening.live.expand();
      await evening.tour.settle(12);
      expect(evening.reads, isFalse);
      expect(evening.live.held, isFalse);
      expect(await evening.heard(), isTrue, reason: 'the same call goes on');
      expect(evening.lines, hasLength(1));

      await evening.end();
      expect(evening.reads, isFalse);
      expect(find.text('Keep listening'), findsOneWidget);
    });
  });

  testWidgets('starting a call pauses Listen, which offers to carry on', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.read(aloud: true);
      expect(evening.reads, isTrue);

      await evening.talk();
      expect(evening.reads, isFalse);
      expect(await evening.heard(), isTrue);

      await evening.end();
      expect(find.byType(LiveStage), findsNothing);
      expect(evening.reads, isFalse, reason: 'the reader decides');
      await evening.photograph('listen-after-call');
      await evening.tour.tap('Keep listening');
      expect(evening.reads, isTrue);
    });
  });

  testWidgets('a call that found nothing playing offers nothing', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      await evening.end();
      expect(find.text('Keep listening'), findsNothing);
      expect(evening.reads, isFalse);
    });
  });

  testWidgets('ending a call that gave way leaves Listen playing', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      await evening.minimise();
      await evening.read(aloud: true);
      await evening.end();
      expect(evening.reads, isTrue);
      expect(find.text('Keep listening'), findsNothing);
    });
  });
}
