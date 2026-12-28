import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'made_at.dart';

final _known = Expando<bool>();

bool _ours(Element element) => _known[element] ??= _isOurs(element);

bool _isOurs(Element element) {
  if (madeIn(element.widget) != null) return true;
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

bool _fadesAlone(Element element) {
  final made = madeIn(element.widget);
  return made != null && !made.startsWith('lib/ui/glass_surface.dart');
}

bool _shaded(Widget widget) => switch (widget) {
  DecoratedBox(decoration: BoxDecoration(:final boxShadow?)) => boxShadow.any(
    (shadow) => shadow.color.a > 0,
  ),
  PhysicalModel(:final elevation, :final shadowColor) ||
  PhysicalShape(
    :final elevation,
    :final shadowColor,
  ) => elevation > 0 && shadowColor.a > 0,
  _ => false,
};

bool _dims(Widget widget) => switch (widget) {
  ColoredBox(:final color) ||
  DecoratedBox(
    decoration: BoxDecoration(
      :final color?,
      borderRadius: null,
      shape: BoxShape.rectangle,
    ),
  ) => color.a > 0 && color.a < 1,
  _ => false,
};

bool _clips(Widget widget) =>
    widget is ClipRRect ||
    widget is ClipRSuperellipse ||
    widget is ClipPath ||
    widget is ClipOval;

Rect? _placed(Element element) {
  final box = element.findRenderObject();
  if (box is! RenderBox || !box.attached || !box.hasSize) return null;
  final place = MatrixUtils.transformRect(
    box.getTransformTo(null),
    Offset.zero & box.size,
  );
  return place.isFinite && !place.isEmpty ? place : null;
}

bool _lidOver(Rect lid, Rect box) =>
    lid.inflate(1).contains(box.topLeft) &&
    lid.inflate(1).contains(box.bottomRight) &&
    lid.width < box.width + 24 &&
    lid.height < box.height + 24;

bool _covers(Element element) => switch (element.widget) {
  Scaffold(:final backgroundColor) =>
    (backgroundColor ?? Theme.of(element).scaffoldBackgroundColor).a == 1,
  ColoredBox(:final color) => color.a == 1,
  DecoratedBox(decoration: BoxDecoration(gradient: final ground?)) =>
    ground.colors.every((color) => color.a == 1),
  Material(:final type, :final color) =>
    type != MaterialType.transparency && color?.a == 1,
  _ => false,
};

bool _paints(Widget widget) => switch (widget) {
  CustomPaint(:final painter, :final foregroundPainter) =>
    painter != null || foregroundPainter != null,
  ColoredBox(:final color) => color.a > 0,
  DecoratedBox(decoration: BoxDecoration(:final color, :final gradient)) =>
    gradient != null || (color?.a ?? 0) > 0,
  RichText() || RawImage() => true,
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

bool _paintsIn(Element fade, Element element) {
  final layer = fade.findRenderObject();
  RenderObject? above = element.findRenderObject();
  while (above != null && above != layer) {
    above = above.parent;
  }
  return above != null;
}

Set<String> fadedGlass(WidgetTester tester) {
  final found = <String>{};
  final shaded = <(Rect, Element)>[];
  void look(Element element, Element? fade, Rect? clip) {
    final widget = element.widget;
    if (widget is OverlayPortal && fade != null) {
      element.visitChildren(
        (portal) => portal.visitChildren(
          (child) => look(child, _paintsIn(fade, child) ? fade : null, clip),
        ),
      );
      return;
    }
    if (widget is GlassPane && fade != null) {
      found.add('${madeAt(fade)} fades ${madeAt(element)}');
    }
    if (_shaded(widget)) {
      if (fade != null && _fadesAlone(fade)) {
        found.add('${madeAt(fade)} fades the shadow of ${madeAt(element)}');
      }
      if (_placed(element) case final place?) shaded.add((place, element));
    } else if (_dims(widget)) {
      final lid = _placed(element);
      final rounded = lid != null && clip != null && _lidOver(clip, lid);
      for (final (place, box) in shaded) {
        if (lid != null && !rounded && _lidOver(lid, place)) {
          found.add('${madeAt(element)} is a square lid on ${madeAt(box)}');
        }
      }
    }
    if (widget is FadedGlass) _besides(element, element, found);
    final under = _covers(element) || _grounded(element)
        ? null
        : _fades(element)
        ? element
        : fade;
    final inside = _clips(widget) ? _placed(element) : clip;
    element.visitChildren((child) => look(child, under, inside));
  }

  look(tester.binding.rootElement!, null, null);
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
