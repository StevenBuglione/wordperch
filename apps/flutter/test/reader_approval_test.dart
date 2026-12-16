import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/approval/passage_approval.dart';
import 'package:wordperch_playground/presets.dart';

void main() {
  testWidgets(
    'Small desktop keeps account and cost in view while the passage scrolls',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(370, 380);
      addTearDown(t.view.reset);
      final loader = FontLoader('Inter')
        ..addFont(rootBundle.load('assets/inter.ttf'));
      await loader.load();
      final decisions = <bool>[];
      await t.pumpWidget(
        MaterialApp(
          theme: ThemeData(fontFamily: 'Inter'),
          home: Scaffold(
            body: PassageApproval(
              label: 'Birch',
              account: 2,
              live: true,
              passage: 'Elin left before the ferry sailed. ' * 16,
              decide: decisions.add,
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      final notice = find.textContaining('plan or credits');
      final account = find.text('Birch · Account 2');
      final buttons = find.text('Cancel');
      expect(account.hitTestable(), findsOneWidget);
      final y = t.getTopLeft(account).dy;
      expect(t.getBottomLeft(notice).dy, lessThan(t.getTopLeft(buttons).dy));
      final quote = find.textContaining('Elin');
      final position = t.getTopLeft(quote).dy;
      await t.dragFrom(
        t.getCenter(find.byType(SingleChildScrollView).first),
        const Offset(0, -180),
      );
      await t.pumpAndSettle();
      expect(t.getTopLeft(quote).dy, lessThan(position));
      expect(t.getTopLeft(account).dy, y);
      expect(notice.hitTestable(), findsOneWidget);
      expect(decisions, isEmpty);
      await t.sendKeyEvent(LogicalKeyboardKey.tab);
      await t.pumpAndSettle();
      await t.sendKeyEvent(LogicalKeyboardKey.enter);
      expect(decisions, [true]);
    },
  );
  for (final d in Display.values) {
    testWidgets(
      '${d.name}: isolated review keeps cancel first and both decisions reachable',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final decisions = <bool>[];
        for (final step in ['practice', 'target', 'plan', 'account']) {
          final live = step == 'plan' || step == 'account';
          await t.pumpWidget(
            MaterialApp(
              home: Scaffold(
                body: MediaQuery(
                  data: MediaQueryData(
                    size: Size(d.w, d.h),
                    textScaler: TextScaler.linear(1.45),
                  ),
                  child: PassageApproval(
                    key: ValueKey(step),
                    label: 'Sample ${'B' * 91}',
                    passage: step == 'account'
                        ? 'This passage is a test. ' * 18
                        : 'Mara left the old iron key with Jory by the river.',
                    live: live,
                    target: step == 'target' ? 'TV 100200' : '',
                    account: step == 'account' ? 2 : null,
                    decide: decisions.add,
                  ),
                ),
              ),
            ),
          );
          await t.pumpAndSettle();
          expect(t.takeException(), isNull);
          final allow = find.text('Allow once'), cancel = find.text('Cancel');
          expect(allow.hitTestable(), findsOneWidget);
          expect(cancel.hitTestable(), findsOneWidget);
          expect(t.getRect(cancel).right, lessThan(t.getRect(allow).left));
          expect(
            find.textContaining('Match TV'),
            step == 'target' ? findsOneWidget : findsNothing,
          );
          expect(
            find.textContaining('plan or credits'),
            live ? findsOneWidget : findsNothing,
          );
          expect(decisions, isEmpty);
          await t.sendKeyEvent(LogicalKeyboardKey.enter);
          await t.pumpAndSettle();
          expect(decisions, [false]);
          decisions.clear();
        }
      },
    );
  }
}
