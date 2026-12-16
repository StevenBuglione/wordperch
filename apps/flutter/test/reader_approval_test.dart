import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/approval/passage_approval.dart';
import 'package:wordperch_playground/presets.dart';

void main() {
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
