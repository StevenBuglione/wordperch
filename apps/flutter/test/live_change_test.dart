import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/helpers.dart';
import 'package:wordperch_playground/reader/live/stage/change.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/studio/chat_preview/answered.dart';

import 'support/live_call.dart';
import 'support/phone_tour.dart';
import 'support/pictures.dart';

const _id = 'sample-helper-1';
const _keep = 'Keep this change', _leave = 'Not now';
const _asks = 'Can my Sunday book come on Saturday?';

extension on Call {
  HelperDesk get helpers => live.desk.session.helpers;

  Future<void> suggest() async {
    tour.library.helpers.keep('sunday-pick');
    await ask(_asks);
    await say({'type': 'card', 'card': suggestedSaturday});
    await finish('It would come on Saturdays instead.');
    await pass(1500);
  }

  Future<void> tap(String words) async {
    await tester.tap(find.text(words).hitTestable());
    await tour.settle(20);
    await pass(600);
  }

  Future<bool> tabTo(String words) async {
    for (var at = 0; at < 60; at++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pump();
      final on = FocusManager.instance.primaryFocus?.context;
      if (on != null &&
          find
              .descendant(
                of: find.byWidget(on.widget),
                matching: find.text(words),
              )
              .evaluate()
              .isNotEmpty) {
        return true;
      }
    }
    return false;
  }
}

Finder _says(String words) => find
    .descendant(
      of: find.byType(LiveChange),
      matching: find.textContaining(words, findRichText: true),
    )
    .hitTestable();

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('the app says it can show a card in a live conversation', (
    tester,
  ) async {
    await calling(tester, (call) async {
      final opened = call.wire.sent.first as Map;
      expect((opened['type'], opened['cards']), ('open', true));
    });
  });

  testWidgets('a change asked for aloud waits under the answer until Keep', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.suggest();
      expect(_says('Every Sunday at 4 pm'), findsOneWidget);
      expect(_says('Every Saturday at 4 pm'), findsOneWidget);
      final before = await call.helpers.page(_id);
      await takePicture(tester, 'live-change');

      await call.ask('Yes, keep it.');
      await call.finish('Press Keep and it is done.');
      expect(find.text(_keep).hitTestable(), findsOneWidget);
      expect((await call.helpers.page(_id)).fingerprint, before.fingerprint);

      await call.tap(_keep);
      expect(_says('Kept. Next: Saturday at 4 pm'), findsOneWidget);
      expect(find.text(_keep), findsNothing);
      await takePicture(tester, 'live-change-kept');
      final after = await call.helpers.page(_id);
      expect(after.fingerprint, isNot(before.fingerprint));
      await call.pass(9000);
      expect(find.byType(LiveChange), findsNothing);
      expect(call.live.phase, isNot(LivePhase.ended));
    });
  });

  testWidgets('a keyboard keeps the change', (tester) async {
    await calling(tester, (call) async {
      await call.suggest();
      expect(await call.tabTo(_keep), isTrue);
      await takePicture(tester, 'live-change-keys');
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await call.tour.settle(20);
      expect(_says('Kept. Next: Saturday at 4 pm'), findsOneWidget);
    });
  });

  testWidgets('Not now puts the change away and changes nothing', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.suggest();
      final before = await call.helpers.page(_id);
      await call.tap(_leave);
      expect(find.byType(LiveChange), findsNothing);
      await call.ask('Who is Mara?');
      await call.finish('She draws the coast.');
      expect(find.byType(LiveChange), findsNothing);
      expect((await call.helpers.page(_id)).fingerprint, before.fingerprint);
    });
  });

  testWidgets('a change that does not arrive can be kept again', (
    tester,
  ) async {
    var refused = true;
    await calling(
      tester,
      replies: {
        'PATCH me/helpers/$_id': (http.BaseRequest _) =>
            refused ? http.Response('{"code":"helper_failed"}', 503) : null,
      },
      (call) async {
        await call.suggest();
        await call.tap(_keep);
        expect(find.text(_keep).hitTestable(), findsOneWidget);
        refused = false;
        await call.pass(6000);
        await call.tap(_keep);
        expect(_says('Kept. Next: Saturday at 4 pm'), findsOneWidget);
      },
    );
  });

  testWidgets('a picture for the next question takes the place of the change', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.suggest();
      await call.ask('Who is Tomas?');
      await call.say(shownPicture(call.turn));
      await call.finish('He keeps the ferry.');
      await call.pass(1500);
      expect(call.live.stage.show.shown, isNotNull);
      expect(find.byType(LiveChange), findsNothing);
    });
  });

  for (final scale in [1.0, 2.0, 3.1]) {
    testWidgets('the change fits beside the talk at $scale text', (
      tester,
    ) async {
      await calling(tester, textScale: scale, (call) async {
        await call.suggest();
        expect(tester.takeException(), isNull);
        final card = tester.getRect(find.byType(LiveChange));
        expect(card.bottom, lessThan(call.orb.bottom));
        expect(card.height, lessThan(phone.height * .67));
        await takePicture(tester, 'live-change-$scale');
        await tester.ensureVisible(find.text(_leave));
        await call.tour.settle(20);
        final keep = tester.getRect(find.text(_keep).hitTestable());
        expect(keep.right, lessThanOrEqualTo(phone.width));
        expect(find.text(_leave).hitTestable(), findsOneWidget);
        await takePicture(tester, 'live-change-$scale-end');
        await call.tap(_keep);
        expect(find.text(_keep), findsNothing);
      });
    });
  }
}
