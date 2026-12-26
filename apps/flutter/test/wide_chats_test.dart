import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/header.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';
import 'package:wordperch_playground/reader/step_aside.dart';
import 'package:wordperch_playground/reader/wide/column.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/phone_tour.dart';

const _question = 'Who has the second key?';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, scale) in const [
    (Size(620, 900), 1.0),
    (Size(834, 1194), 1.0),
    (Size(834, 1194), 1.9),
    (Size(1194, 834), 1.0),
    (Size(1440, 900), 1.0),
    (Size(1920, 1080), 1.0),
  ]) {
    testWidgets(
      'a question can be asked from Chats at $window and $scale',
      variant: const TargetPlatformVariant({TargetPlatform.linux}),
      (tester) async {
        await PhoneTour.run(tester, screen: window, textScale: scale, (
          tour,
        ) async {
          await tour.visit(['chats']);
          if (find.byType(Composer).evaluate().isEmpty) {
            await tour.tap('New chat');
          }
          await tour.settle(40);
          final field = tester.getRect(find.byType(Composer).hitTestable());
          expect(field.width, lessThanOrEqualTo(WideColumn.words));
          expect(field.bottom, lessThanOrEqualTo(window.height));
          if (find.byType(WideTabs).evaluate().isNotEmpty) {
            final tabs = tester.getRect(find.byType(WideTabs));
            for (final piece
                in find
                    .descendant(
                      of: find.byType(ChatHeader).hitTestable(),
                      matching: find.byType(Text),
                    )
                    .evaluate()) {
              final box = piece.renderObject! as RenderBox;
              final at = box.localToGlobal(Offset.zero) & box.size;
              expect(at.overlaps(tabs), isFalse, reason: '${piece.widget}');
            }
          }
          await tester.enterText(find.byType(TextField).last, _question);
          await tester.sendKeyEvent(LogicalKeyboardKey.enter);
          await tour.settle(40);
          expect(find.text(_question), findsWidgets);
          expect(tester.takeException(), isNull);
        });
      },
    );
  }

  testWidgets('the book bar steps aside without waiting to be rebuilt', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(1440, 900), (tour) async {
      final session = tour.session;
      session.resumeShown.value = null;
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: StepAside(
            PlayerAside(session, const _RestingBook(), home: true),
            0,
          ),
        ),
      );
      expect(find.text('resting').hitTestable(), findsOneWidget);
      session.resumeShown.value = 'resting';
      await tester.pumpAndSettle();
      expect(find.text('resting').hitTestable(), findsNothing);
    });
  });
}

class _RestingBook extends ShelfPlayer {
  const _RestingBook();
  @override
  String get restingBook => 'resting';

  @override
  Widget atCollapse(double fraction) => this;

  @override
  Widget build(BuildContext context) => const Text('resting');
}
