import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'ground.dart';
import 'shades.dart';

class ClockInk extends StatefulWidget {
  const ClockInk({
    required this.resting,
    required this.show,
    required this.child,
    this.canvas,
    this.wear,
    this.shades,
    super.key,
  });
  final Color? canvas;
  final ValueChanged<Color>? wear;
  final Shades? shades;
  final Brightness resting;
  final ValueChanged<Brightness> show;
  final Widget child;

  static const spots = [.13, .2, .8, .9];

  static void onSystem(Brightness ink) => SystemChrome.setSystemUIOverlayStyle(
    ink == Brightness.light
        ? SystemUiOverlayStyle.light
        : SystemUiOverlayStyle.dark,
  );

  @override
  State<ClockInk> createState() => _ClockInkState();
}

class _ClockInkState extends State<ClockInk> {
  final sheet = GlobalKey();
  Color? worn, canvas, ground;

  @override
  void initState() {
    super.initState();
    _follow();
  }

  void _follow() => SchedulerBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    _look();
    _wear();
    _follow();
  });

  void _wear() {
    final wear = widget.wear;
    final page = sheet.currentContext?.findRenderObject();
    if (wear == null || page is! _RenderSheet || !page.hasSize) return;
    final clockHasItsOwnBar = MediaQuery.paddingOf(context).top == 0;
    final edge = clockHasItsOwnBar
        ? page.size.topCenter(const Offset(0, 1))
        : page.size.bottomCenter(const Offset(0, -1));
    if (widget.canvas != canvas) ground = null;
    canvas = widget.canvas;
    final shades = widget.shades;
    final touched = page.touchedAt(edge);
    final surface = page.surfaceIn(touched);
    final marked = page.colorAt(edge);
    final sheetIsHere = surface != null && (shades?.holds(touched) ?? false);
    if (!sheetIsHere) ground = marked ?? surface ?? ground;
    final behind = ground ?? canvas;
    final next = sheetIsHere || behind == null
        ? surface
        : shades?.over(behind) ?? behind;
    if (next == null || next == worn) return;
    worn = next;
    wear(next);
  }

  void _look() {
    final page = sheet.currentContext?.findRenderObject();
    final height = MediaQuery.paddingOf(context).top;
    if (page is! _RenderSheet || !page.hasSize || height <= 0) {
      return widget.show(widget.resting);
    }
    final still = widget.resting == Brightness.light ? 0.0 : 1.0;
    widget.show(
      clockInk([
        for (final across in ClockInk.spots)
          page.lightAt(Offset(page.size.width * across, height * .56)) ?? still,
      ], widget.resting),
    );
  }

  @override
  Widget build(BuildContext context) => _Sheet(key: sheet, child: widget.child);
}

class _Sheet extends SingleChildRenderObjectWidget {
  const _Sheet({super.key, super.child});

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderSheet();
}

class _RenderSheet extends RenderRepaintBoundary {
  double? lightAt(Offset spot) {
    final painted = layer;
    if (painted is! OffsetLayer) return null;
    for (final found
        in painted.findAllAnnotations<Ground>(spot + painted.offset).entries) {
      final light = found.annotation.lightAt(found.localPosition);
      if (light != null) return light;
    }
    return null;
  }

  Color? colorAt(Offset spot) {
    final painted = layer;
    if (painted is! OffsetLayer) return null;
    for (final found
        in painted.findAllAnnotations<Ground>(spot + painted.offset).entries) {
      if (found.annotation case PlainGround(:final color?)) return color;
    }
    return null;
  }

  Set<HitTestTarget> touchedAt(Offset spot) {
    final touched = BoxHitTestResult();
    hitTest(touched, position: spot);
    return {for (final entry in touched.path) entry.target};
  }

  Color? surfaceIn(Set<HitTestTarget> touched) {
    for (final target in touched) {
      final (color, width) = switch (target) {
        final RenderPhysicalModel model => (model.color, model.size.width),
        final RenderPhysicalShape shape => (shape.color, shape.size.width),
        _ => (null, 0.0),
      };
      if (color != null && color.a == 1 && width >= size.width) return color;
    }
    return null;
  }
}
