import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import '../domain/menu_drop.dart';
import 'glass_layer.dart';

final dropInk = ShaderSource(
  'shaders/drop.frag',
  canvas: true,
  rehearse: _drawOnce,
);

Future<void> _drawOnce(ui.FragmentProgram program) async {
  const area = Rect.fromLTWH(0, 0, 32, 32);
  Future<ui.Image> drawn(void Function(Canvas canvas) draw) async {
    final recorder = ui.PictureRecorder();
    draw(Canvas(recorder, area));
    final picture = recorder.endRecording();
    final image = await picture.toImage(32, 32);
    picture.dispose();
    return image;
  }

  final ink = await drawn((canvas) => canvas.drawRect(area, Paint()));
  final shader = program.fragmentShader()
    ..setImageSampler(0, ink, filterQuality: FilterQuality.medium);
  final seen = await drawn(
    (canvas) => canvas
      ..saveLayer(
        area,
        Paint()
          ..imageFilter = ui.ImageFilter.blur(
            sigmaX: 7,
            sigmaY: 7,
            tileMode: TileMode.decal,
          ),
      )
      ..drawRect(area, Paint()..shader = shader)
      ..restore(),
  );
  if (kIsWeb) await seen.toByteData();
  seen.dispose();
  shader.dispose();
  ink.dispose();
}

class InkSheet extends SingleChildRenderObjectWidget {
  const InkSheet({required super.child, super.key});

  @override
  RenderInkSheet createRenderObject(BuildContext context) => RenderInkSheet();
}

class RenderInkSheet extends RenderProxyBox {
  ui.Image? copy(double ratio) {
    if (!attached || !hasSize || size.isEmpty) return null;
    final layer = OffsetLayer();
    final area = Offset.zero & size;
    final page = _InkPage(layer, area);
    super.paint(page, Offset.zero);
    page.finish();
    final image = layer.toImageSync(area, pixelRatio: ratio);
    layer.dispose();
    return image;
  }
}

class _InkPage extends PaintingContext {
  _InkPage(super.containerLayer, super.estimatedBounds);

  void finish() => stopRecordingIfNeeded();
}

typedef PoseOf = DropPose Function(Size size);

class DropInkPainter extends SnapshotPainter {
  DropInkPainter({
    required this.motion,
    required this.pose,
    required this.icon,
    required this.ratio,
    required this.moves,
  }) {
    motion.addListener(notifyListeners);
    dropInk
      ..prepare()
      ..addListener(notifyListeners);
  }
  final Listenable motion;
  final PoseOf pose;
  final ui.Image? Function(double ratio) icon;
  final ValueGetter<double> ratio;
  final ValueGetter<bool> moves;
  ui.FragmentShader? _words, _icon;

  @override
  void dispose() {
    motion.removeListener(notifyListeners);
    dropInk.removeListener(notifyListeners);
    _words?.dispose();
    _icon?.dispose();
    super.dispose();
  }

  @override
  void paint(
    PaintingContext context,
    Offset offset,
    Size size,
    PaintingContextCallback painter,
  ) {
    if (!moves()) return painter(context, offset);
    final now = pose(size);
    if (now.words.strength > 0) painter(context, offset);
    final canvas = context.canvas
      ..save()
      ..translate(offset.dx, offset.dy);
    _button(canvas, now, ratio());
    canvas.restore();
  }

  @override
  void paintSnapshot(
    PaintingContext context,
    Offset offset,
    Size size,
    ui.Image image,
    Size sourceSize,
    double pixelRatio,
  ) {
    final now = pose(size);
    final canvas = context.canvas
      ..save()
      ..translate(offset.dx, offset.dy);
    _face(
      canvas,
      now,
      now.words,
      image,
      size,
      pixelRatio,
      _words ??= dropInk.value?.fragmentShader(),
    );
    _button(canvas, now, pixelRatio);
    canvas.restore();
  }

  void _button(Canvas canvas, DropPose now, double ratio) {
    if (now.icon.strength <= 0) return;
    if (icon(ratio) case final drawn?) {
      _face(
        canvas,
        now,
        now.icon,
        drawn,
        Size(drawn.width / ratio, drawn.height / ratio),
        ratio,
        _icon ??= dropInk.value?.fragmentShader(),
      );
    }
  }

  void _face(
    Canvas canvas,
    DropPose pose,
    DropFace face,
    ui.Image image,
    Size size,
    double ratio,
    ui.FragmentShader? shader,
  ) {
    if (face.strength <= 0 || pose.reach.isEmpty) return;
    final area = pose.reach.inflate(16);
    final place = Rect.fromCenter(
      center: face.middle,
      width: size.width * face.scale,
      height: size.height * face.scale,
    );
    final soft = face.blur > .05;
    if (soft) {
      canvas.saveLayer(
        area,
        Paint()
          ..imageFilter = ui.ImageFilter.blur(
            sigmaX: face.blur,
            sigmaY: face.blur,
            tileMode: TileMode.decal,
          ),
      );
    }
    if (shader == null) {
      final whole = Offset.zero & Size(image.width / 1, image.height / 1);
      canvas
        ..save()
        ..clipRSuperellipse(
          RSuperellipse.fromRectAndRadius(
            pose.body.outerRect,
            pose.body.tlRadius,
          ),
        )
        ..drawImageRect(
          image,
          whole,
          place,
          Paint()
            ..filterQuality = FilterQuality.medium
            ..color = Color.fromRGBO(0, 0, 0, face.strength),
        )
        ..restore();
    } else {
      _write(shader, pose, face, place, ratio);
      shader.setImageSampler(0, image, filterQuality: FilterQuality.medium);
      canvas.drawRect(area, Paint()..shader = shader);
    }
    if (soft) canvas.restore();
  }

  void _write(
    ui.FragmentShader shader,
    DropPose pose,
    DropFace face,
    Rect place,
    double ratio,
  ) {
    var at = 0;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        shader.setFloat(at++, value);
      }
    }

    void box(Rect box) =>
        put(box.center.dx, box.center.dy, box.width / 2, box.height / 2);
    final tip = pose.tip;
    final (reach, curve) = GlassShape(
      pose.body.outerRect,
      pose.body.tlRadiusX,
    ).corner;
    put(place.left, place.top, place.width, place.height);
    put(pose.melt, ratio, face.strength, 0);
    box(pose.body.outerRect);
    box(tip?.outerRect ?? Rect.zero);
    put(reach, curve, tip?.tlRadiusX ?? 0, 2);
    put(GlassForm.bend * face.bend, GlassForm.band, GlassForm.reachOfBend, 0);
  }

  @override
  bool shouldRepaint(DropInkPainter oldPainter) => true;
}
