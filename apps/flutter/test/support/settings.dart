import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/components.dart' show DetailHeading;

Finder settingsScroll() {
  final pane = find.byType(DetailHeading);
  if (pane.evaluate().isEmpty) return find.byType(Scrollable).first;
  return find
      .descendant(
        of: pane,
        matching: find.byWidgetPredicate(
          (w) => w is Scrollable && w.axisDirection == AxisDirection.down,
        ),
      )
      .first;
}
