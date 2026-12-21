import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/personal.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/device_accounts.dart';

void main() {
  for (final d in Display.values.where((v) => !v.couch)) {
    testWidgets('${d.name}: account slots and model preference stay separate', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final sent = <String>[];
      final bridge = PersonalAccounts((path, command) async {
        final slot = command['slot'] ?? 0, action = command['action'];
        sent.add('$slot $action');
        return jsonEncode({
          'state': slot == 1 ? 'PLAN' : 'SIGNED_OUT',
          if (action == 'LIST_MODELS')
            'models': {
              'rows': [
                {'title': 'Sample A', 'choice': 'b' * 43},
              ],
            },
        });
      });
      await t.pumpWidget(
        DisplayScope(
          false,
          child: MaterialApp(
            home: Scaffold(
              body: ListView(
                children: [
                  DeviceAccountRow(bridge, 'reader', PersonalProvider.chatgpt),
                ],
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      Future<void> push(String title) async {
        final item = find.text(title).last;
        await t.ensureVisible(item);
        await t.pumpAndSettle();
        await t.tap(item);
        await t.pumpAndSettle();
      }

      await push('ChatGPT');
      final button = t.getSemantics(find.text('Account 2 · Switch or add'));
      expect(button.label, 'Account 2 · Switch or add');
      await push('Account 2 · Switch or add');
      await push('Account 1');
      expect(find.text('Continue with ChatGPT'), findsOneWidget);
      expect(find.text('Preferred model'), findsNothing);
      await push('Account 1 · Switch or add');
      await push('Account 2');
      await push('Preferred model');
      expect(
        t.getSemantics(find.text('Sample A')).rect.height,
        lessThanOrEqualTo(80),
      );
      await push('Sample A');
      expect(sent.where((s) => !s.endsWith('STATUS')), [
        '1 LIST_MODELS',
        '1 PREFER_MODEL',
      ]);
      expect(t.takeException(), isNull);
    });
  }
}
