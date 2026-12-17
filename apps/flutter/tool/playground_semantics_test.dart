import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/app/route_host.dart';
import 'package:wordperch_playground/catalog/stops.dart';
import 'package:wordperch_playground/catalog/tours.dart';
import 'package:wordperch_playground/playground.dart';
import 'package:wordperch_playground/presets.dart';

/// Opt-in full semantic audit. Each destination starts with a fresh session.
/// Uses the same catalog and private display redirects as the comparison host.
void main() {
  final names = <String>{
    for (final scene in Scene.values) scene.name,
    for (final dest in stops.keys) dest.name,
    ...tours.keys,
  };
  for (final d in Display.values) {
    testWidgets('${d.name} visible tap targets have labels', (t) async {
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final failures = <String>[];
      for (final name in names) {
        final scene =
            Scene.values.where((s) => s.name == name).firstOrNull ?? Scene.home;
        final frame = frameFor(d, name).forScene(scene);
        t.view.physicalSize = Size(frame.w, frame.h);
        await t.pumpWidget(
          Playground(
            d,
            scene,
            target: reviewLinks[name],
            checkpoint: name,
            still: true,
            key: UniqueKey(),
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull, reason: '${d.name} $name');
        final result = await labeledTapTargetGuideline.evaluate(t);
        if (!result.passed) {
          failures.add('${d.name}/$name ${result.reason}');
        }
      }
      await t.pumpWidget(const SizedBox.shrink());
      expect(failures, isEmpty, reason: '${names.length} scenes on ${d.name}');
    }, timeout: const Timeout(Duration(minutes: 6)));
  }
}
