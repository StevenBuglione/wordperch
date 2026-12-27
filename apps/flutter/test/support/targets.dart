import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

typedef Target = ({String name, Rect place});

List<Target> targetsOn(WidgetTester tester) {
  final view = tester.binding.renderViews.first;
  final root = view.owner!.semanticsOwner!.rootSemanticsNode!;
  final screen = Offset.zero & view.size;
  final found = <Target>[];
  void look(SemanticsNode node, Matrix4 above, Rect seen) {
    if (node.isInvisible || node.isMergedIntoParent) return;
    final here = node.transform == null
        ? above
        : above.multiplied(node.transform!);
    final place = MatrixUtils.transformRect(here, node.rect);
    final clip = node.parentPaintClipRect == null
        ? seen
        : seen.intersect(
            MatrixUtils.transformRect(here, node.parentPaintClipRect!),
          );
    final data = node.getSemanticsData();
    if (data.hasAction(ui.SemanticsAction.tap) &&
        !data.flagsCollection.isHidden) {
      final shown = place.intersect(clip);
      if (shown.width > 0 && shown.height > 0) {
        found.add((
          name: data.label.isNotEmpty ? data.label : data.tooltip,
          place: place,
        ));
      }
    }
    node.visitChildren((child) {
      look(child, here, clip);
      return true;
    });
  }

  look(root, Matrix4.identity(), screen);
  return found;
}
