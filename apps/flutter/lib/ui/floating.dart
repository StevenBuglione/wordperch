import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'glass_pane.dart';

class FloatingHere extends StatefulWidget {
  const FloatingHere({required this.child, super.key});
  final Widget child;

  @override
  State<FloatingHere> createState() => _FloatingHereState();
}

class _FloatingHereState extends State<FloatingHere> {
  @override
  void initState() {
    super.initState();
    Floating._kept.add(context);
  }

  @override
  void dispose() {
    Floating._kept.remove(context);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class Floating {
  Floating._();
  static final _kept = <BuildContext>{};
  static const gap = 10.0, _tallest = .4, _highest = .3;

  static BuildContext? lowest(RenderBox stage) {
    BuildContext? found;
    var foot = stage.size.height / 2;
    for (final glass in RenderGlass.standing) {
      if (!_shows(glass.host, glass)) continue;
      for (final shape in glass.shown) {
        final at = _within(glass, shape.box, stage);
        if (at.bottom <= foot || at.height > stage.size.height * _tallest) {
          continue;
        }
        foot = at.bottom;
        found = glass.host;
      }
    }
    return found;
  }

  static List<Rect> over(RenderBox stage, {required RenderObject except}) {
    final limit = stage.size.height * _tallest;
    return [
      for (final glass in RenderGlass.standing)
        if (_shows(glass.host, glass) && !_inside(glass, except))
          for (final shape in glass.shown) _within(glass, shape.box, stage),
      for (final at in _kept)
        if (at.mounted)
          if (at.findRenderObject() case final RenderBox box
              when box.attached && box.hasSize && _shows(at, box))
            _within(box, Offset.zero & box.size, stage),
      ?_typing(stage),
    ].where((rect) => !rect.isEmpty && rect.height < limit).toList();
  }

  static double foot(
    RenderBox stage,
    Iterable<Rect> taken, {
    required double height,
    required double lowest,
  }) {
    var foot = lowest;
    for (var tries = 0; tries <= taken.length; tries++) {
      final met = taken.where(
        (rect) => rect.bottom > foot - height - gap && rect.top < foot + gap,
      );
      if (met.isEmpty) return foot;
      foot = met.map((rect) => rect.top).reduce(math.min) - gap;
      if (foot - height < stage.size.height * _highest) return lowest;
    }
    return foot;
  }

  static bool _inside(RenderObject one, RenderObject other) {
    for (RenderObject? box = one; box != null; box = box.parent) {
      if (box == other) return true;
    }
    return false;
  }

  static Rect? _typing(RenderBox stage) {
    final field = FocusManager.instance.primaryFocus?.context
        ?.findAncestorStateOfType<EditableTextState>();
    if (field == null || !field.mounted) return null;
    final box = field.renderEditable;
    if (!box.attached || !box.hasSize) return null;
    if (box.size.height <= 120) {
      return _within(box, Offset.zero & box.size, stage);
    }
    final at = field.textEditingValue.selection;
    if (!at.isValid) return null;
    final caret = box.getLocalRectForCaret(at.extent);
    return _within(
      box,
      Rect.fromLTRB(0, caret.top, box.size.width, caret.bottom),
      stage,
    );
  }

  static Rect _within(RenderObject from, Rect rect, RenderBox stage) =>
      MatrixUtils.transformRect(from.getTransformTo(stage), rect);

  static bool _shows(BuildContext at, RenderObject from) {
    if (!at.mounted) return false;
    BuildContext? here = at;
    while (here != null) {
      if (ModalRoute.isCurrentOf(here) == false) return false;
      here = here.findAncestorStateOfType<NavigatorState>()?.context;
    }
    for (RenderObject? box = from; box != null; box = box.parent) {
      if (box is RenderOpacity && box.opacity < .5) return false;
      if (box is RenderAnimatedOpacity && box.opacity.value < .5) return false;
      if (box is RenderOffstage && box.offstage) return false;
    }
    return true;
  }
}
