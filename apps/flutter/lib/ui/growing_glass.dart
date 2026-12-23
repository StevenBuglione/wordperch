import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'glass_surface.dart';
import 'phone_glass.dart';
import 'tones.dart';

class StillBackdrop {
  StillBackdrop._(this.image);
  final ui.Image image;
  static const _scale = .5;

  static StillBackdrop? behind(GlobalKey ground, {required bool dark}) {
    final found = ground.currentContext?.findRenderObject();
    if (found is! RenderRepaintBoundary || !found.hasSize) return null;
    var stale = false;
    assert(() {
      stale = found.debugNeedsPaint;
      return true;
    }(), 'only a painted page can be copied');
    if (stale) return null;
    final seen = found.toImageSync(pixelRatio: _scale);
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawImage(
      seen,
      Offset.zero,
      Paint()
        ..imageFilter = dark
            ? artGlass(_scale)
            : ui.ImageFilter.blur(
                sigmaX: 15 * _scale,
                sigmaY: 15 * _scale,
                tileMode: TileMode.clamp,
              ),
    );
    final drawn = recorder.endRecording();
    final image = drawn.toImageSync(seen.width, seen.height);
    drawn.dispose();
    seen.dispose();
    return StillBackdrop._(image);
  }

  void draw(Canvas canvas, Size page) => canvas.drawImageRect(
    image,
    Offset.zero & Size(image.width.toDouble(), image.height.toDouble()),
    Offset.zero & page,
    Paint()..filterQuality = FilterQuality.low,
  );

  void dispose() => image.dispose();
}

class GrowingGlass extends StatefulWidget {
  const GrowingGlass({
    required this.motion,
    required this.shape,
    required this.backdrop,
    required this.child,
    super.key,
  });
  final Listenable motion;
  final ValueGetter<RRect> shape;
  final StillBackdrop? backdrop;
  final Widget child;

  @override
  State<GrowingGlass> createState() => _GrowingGlassState();
}

class _GrowingGlassState extends State<GrowingGlass> {
  final light = ValueNotifier<Offset?>(null);
  static final _dark = artGlass();
  static final _pale = ui.ImageFilter.blur(sigmaX: 15, sigmaY: 15);

  @override
  void dispose() {
    light.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final clear = clearGlass(context);
    final dark = clear && tone == Tones.phoneDark;
    final still = widget.backdrop;
    return CustomPaint(
      painter: _Shadow(
        widget.motion,
        widget.shape,
        dark ? phoneGlassShadow : glassShadow,
      ),
      child: ClipRRect(
        clipper: _Shape(widget.motion, widget.shape),
        child: BackdropFilter(
          enabled: clear && still == null,
          filter: dark ? _dark : _pale,
          child: CustomPaint(
            painter: _Body(
              Listenable.merge([widget.motion, light]),
              widget.shape,
              still,
              dark ? null : glassTint(tone, clear: clear),
              light,
            ),
            foregroundPainter: _Edge(
              Listenable.merge([widget.motion, light]),
              widget.shape,
              light,
              dark: dark,
              paper: tone == Tones.paper,
              clear: clear,
            ),
            child: Listener(
              onPointerDown: dark ? (e) => light.value = e.localPosition : null,
              onPointerUp: (_) => light.value = null,
              onPointerCancel: (_) => light.value = null,
              child: widget.child,
            ),
          ),
        ),
      ),
    );
  }
}

class _Shape extends CustomClipper<RRect> {
  const _Shape(Listenable motion, this.shape) : super(reclip: motion);
  final ValueGetter<RRect> shape;

  @override
  RRect getClip(Size size) => shape();

  @override
  bool shouldReclip(_Shape old) => old.shape != shape;
}

class _Shadow extends CustomPainter {
  const _Shadow(Listenable motion, this.shape, this.shadows)
    : super(repaint: motion);
  final ValueGetter<RRect> shape;
  final List<BoxShadow> shadows;

  @override
  void paint(Canvas canvas, Size size) {
    final area = shape();
    for (final shadow in shadows) {
      canvas.drawRRect(
        area.shift(shadow.offset).inflate(shadow.spreadRadius),
        shadow.toPaint(),
      );
    }
  }

  @override
  bool hitTest(Offset position) => false;

  @override
  bool shouldRepaint(_Shadow old) =>
      old.shape != shape || old.shadows != shadows;
}

class _Body extends CustomPainter {
  const _Body(
    Listenable motion,
    this.shape,
    this.backdrop,
    this.tint,
    this.light,
  ) : super(repaint: motion);
  final ValueGetter<RRect> shape;
  final StillBackdrop? backdrop;
  final LinearGradient? tint;
  final ValueNotifier<Offset?> light;

  @override
  void paint(Canvas canvas, Size size) {
    backdrop?.draw(canvas, size);
    final area = shape().outerRect;
    if (tint case final tint?) {
      canvas.drawRect(area, Paint()..shader = tint.createShader(area));
    }
    TouchLight.draw(canvas, area, light.value);
  }

  @override
  bool shouldRepaint(_Body old) =>
      old.backdrop != backdrop || old.tint != tint || old.shape != shape;
}

class _Edge extends CustomPainter {
  const _Edge(
    Listenable motion,
    this.shape,
    this.light, {
    required this.dark,
    required this.paper,
    required this.clear,
  }) : super(repaint: motion);
  final ValueGetter<RRect> shape;
  final ValueNotifier<Offset?> light;
  final bool dark, paper, clear;

  @override
  void paint(Canvas canvas, Size size) {
    final area = shape();
    if (dark) {
      PhoneRim.draw(canvas, area.outerRect, area.tlRadiusX, light: light.value);
    } else {
      EdgeLight.draw(
        canvas,
        area.outerRect,
        area.tlRadiusX,
        light: paper,
        clear: clear,
      );
    }
  }

  @override
  bool shouldRepaint(_Edge old) =>
      old.shape != shape ||
      old.dark != dark ||
      old.paper != paper ||
      old.clear != clear;
}
