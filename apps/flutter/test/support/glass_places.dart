import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

import 'made_at.dart';
import 'page_measure.dart';

Iterable<String> misplacedGlass(WidgetTester tester) sync* {
  for (final pane in find.byType(GlassPane).evaluate()) {
    final box = pane.renderObject! as RenderBox;
    if (!box.hasSize || box.size.isEmpty) continue;
    var seen = true;
    String? wrong;
    pane.visitAncestorElements((above) {
      if (hidden(above)) seen = false;
      wrong ??= switch (above.widget) {
        GlassPane() => 'on glass',
        PinnedHeaderSliver() || SliverPersistentHeader() => '',
        Viewport() || ShrinkWrappingViewport() => 'in a list',
        SingleChildScrollView() => 'in a list',
        _ => null,
      };
      return seen;
    });
    if (seen && (wrong?.isNotEmpty ?? false)) {
      yield 'glass $wrong at ${madeAt(pane)}';
    }
  }
}
