import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1194, 834),
    Size(1416, 2423),
    Size(1440, 900),
    Size(1920, 1080),
  ]) {
    testWidgets('Talk starts a call from Chats at $window', (tester) async {
      var calls = 0;
      await PhoneTour.run(
        tester,
        screen: window,
        around: (app, library) {
          final talks = PreviewTalks(() => library.books)
            ..hold = PreviewHold.listening;
          return VoiceScope(
            (agent, deeds, audio) {
              calls++;
              return talks.create(agent, deeds, audio);
            },
            audio: () => PreviewSound(mouth: talks.mouth),
            child: app,
          );
        },
        (tour) async {
          await tour.visit(['chats']);
          if (find.bySemanticsLabel('Talk').hitTestable().evaluate().isEmpty) {
            await tour.tap('New chat');
          }
          await tour.settle(20);
          await tour.tap('Talk');
          await tour.settle(40);
          expect(calls, 1);
          final stage = find.byType(LiveStage);
          expect(stage, findsOneWidget);
          expect(
            find
                .descendant(of: stage, matching: find.text('End'))
                .hitTestable(),
            findsOneWidget,
          );
        },
      );
    });
  }
}
