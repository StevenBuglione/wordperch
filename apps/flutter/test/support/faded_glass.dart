import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'made_at.dart';

bool _ours(Element element) {
  if (debugIsWidgetLocalCreation(element.widget)) return true;
  var switches = false;
  element.visitAncestorElements((above) {
    switches = above.widget is AnimatedSwitcher;
    return !switches && above.widget is! Overlay;
  });
  return switches;
}

bool _fades(Element element) => switch (element.widget) {
  Opacity(:final opacity) => opacity > 0 && opacity < 1,
  FadeTransition() => _ours(element),
  AnimatedOpacity() ||
  SliverOpacity() ||
  SliverFadeTransition() ||
  ShaderMask() ||
  ColorFiltered() ||
  ImageFiltered() => true,
  _ => false,
};

bool _covers(Element element) => switch (element.widget) {
  Scaffold(:final backgroundColor) =>
    (backgroundColor ?? Theme.of(element).scaffoldBackgroundColor).a == 1,
  ColoredBox(:final color) => color.a == 1,
  Material(:final type, :final color) =>
    type != MaterialType.transparency && color?.a == 1,
  _ => false,
};

bool _paints(Widget widget) => switch (widget) {
  CustomPaint(:final painter, :final foregroundPainter) =>
    painter != null || foregroundPainter != null,
  ColoredBox(:final color) => color.a > 0,
  RichText() || RawImage() || DecoratedBox() => true,
  _ => false,
};

bool _grounded(Element element) {
  final widget = element.widget;
  if (widget is! Stack) return false;
  return widget.children.any(
    (child) => switch (child) {
      Positioned(
        child: IgnorePointer(child: ColoredBox(:final color)),
        left: 0.0,
        right: 0.0,
      ) =>
        color.a == 1,
      _ => false,
    },
  );
}

void _besides(Element faded, Element element, Set<String> found) {
  element.visitChildren((child) {
    final widget = child.widget;
    if (widget is GlassSurface ||
        widget is GlassPane ||
        widget is BesideGlass) {
      return;
    }
    if (_paints(widget)) {
      found.add('${madeAt(child)} stays while ${madeAt(faded)} fades');
      return;
    }
    _besides(faded, child, found);
  });
}

Set<String> fadedGlass(WidgetTester tester) {
  final found = <String>{};
  void look(Element element) {
    final widget = element.widget;
    if (widget is GlassPane) {
      element.visitAncestorElements((above) {
        if (_covers(above) || _grounded(above)) return false;
        if (_fades(above)) {
          found.add('${madeAt(above)} fades ${madeAt(element)}');
        }
        return true;
      });
    }
    if (widget is FadedGlass) _besides(element, element, found);
    element.visitChildren(look);
  }

  look(tester.binding.rootElement!);
  return found;
}

class GlassWatch {
  GlassWatch._(this._tester);

  static GlassWatch? _open;
  static bool _hooked = false;

  final WidgetTester _tester;
  final found = <String>{};

  static GlassWatch start(WidgetTester tester) {
    if (!_hooked) {
      _hooked = true;
      tester.binding.addPersistentFrameCallback((_) => _open?._look());
    }
    return _open = GlassWatch._(tester);
  }

  void _look() => found.addAll(fadedGlass(_tester));

  void stop() {
    if (_open == this) _open = null;
  }
}
