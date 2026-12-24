import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'ground.dart';

class ClockInk extends StatefulWidget {
  const ClockInk({
    required this.resting,
    required this.show,
    required this.child,
    this.canvas,
    this.wear,
    super.key,
  });
  final Color? canvas;
  final ValueChanged<Color>? wear;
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
  Color? worn, canvas;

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
    final kept = widget.canvas == canvas ? worn : null;
    canvas = widget.canvas;
    final next = page.colorAt(edge) ?? kept ?? widget.canvas;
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
    final touched = BoxHitTestResult();
    hitTest(touched, position: spot);
    for (final entry in touched.path) {
      if (entry.target case final RenderPhysicalModel surface
          when surface.color.a == 1 && surface.size.width >= size.width) {
        return surface.color;
      }
    }
    return null;
  }
}
