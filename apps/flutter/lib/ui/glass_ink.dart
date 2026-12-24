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
  rehearse: _rehearse,
);

Future<ui.Image> _drawn(int side, void Function(Canvas canvas) draw) async {
  final recorder = ui.PictureRecorder();
  draw(Canvas(recorder, Rect.fromLTWH(0, 0, side / 1, side / 1)));
  final picture = recorder.endRecording();
  final image = await picture.toImage(side, side);
  picture.dispose();
  return image;
}

Future<List<AsyncCallback>> _rehearse(ui.FragmentProgram program) async {
  final ink = await _drawn(
    32,
    (canvas) => canvas.drawRect(const Rect.fromLTWH(0, 0, 32, 32), Paint()),
  );
  final shader = program.fragmentShader()
    ..setImageSampler(0, ink, filterQuality: FilterQuality.medium);
  return [
    if (kIsWeb) ..._everyBlurOnce(shader, ink) else () => _drawOnce(shader),
    () async {
      shader.dispose();
      ink.dispose();
    },
  ];
}

Future<void> _drawOnce(ui.FragmentShader shader, {double blur = 7}) async {
  const area = Rect.fromLTWH(0, 0, 32, 32);
  void draw(Canvas canvas) => canvas.drawRect(area, Paint()..shader = shader);
  if (blur == 0) return _drawnAndRead(32, draw);
  final seen = await _drawn(32, (canvas) {
    canvas.saveLayer(
      area,
      Paint()
        ..imageFilter = ui.ImageFilter.blur(
          sigmaX: blur,
          sigmaY: blur,
          tileMode: TileMode.decal,
        ),
    );
    draw(canvas);
    canvas.restore();
  });
  seen.dispose();
}

Future<void> _drawnAndRead(int side, void Function(Canvas canvas) draw) async {
  final seen = await _drawn(side, draw);
  final spot = await _drawn(
    1,
    (canvas) => canvas.drawImage(seen, Offset.zero, Paint()),
  );
  await spot.toByteData();
  spot.dispose();
  seen.dispose();
}

(bool, int) _kernel(double sigma) {
  var left = sigma;
  while (left > 4) {
    left /= 2;
  }
  return (sigma > 4, (3 * left).ceil());
}

double _areaOf(DropPose pose) => pose.reach.width * pose.reach.height;

Iterable<(DropPose, DropFace)> _everyBlur(
  double ratio, {
  required Rect button,
  required Rect menu,
}) {
  final drawn = <(bool, int), List<(DropPose, DropFace)>>{};
  for (final drop in [MenuDrop.opens, MenuDrop.closes]) {
    for (var step = 0; step <= 60; step++) {
      final pose = drop.at(step / 60, button: button, menu: menu, joined: true);
      for (final face in [pose.words, pose.icon]) {
        if (face.strength <= 0 || pose.reach.isEmpty) continue;
        final blur = face.blur > .05 ? face.blur * ratio : 0.0;
        (drawn[_kernel(blur)] ??= []).add((pose, face));
      }
    }
  }
  return drawn.values.expand((all) {
    final sized = [...all]
      ..sort((a, b) => _areaOf(a.$1).compareTo(_areaOf(b.$1)));
    return {sized.first, sized[sized.length ~/ 2], sized.last};
  });
}

List<AsyncCallback> _everyBlurOnce(ui.FragmentShader shader, ui.Image ink) {
  final ratio =
      WidgetsBinding.instance.platformDispatcher.views.first.devicePixelRatio;
  return [
    () => _drawOnce(shader, blur: 0),
    for (final (button, menu) in const [
      (Rect.fromLTWH(18.3, 18.3, 11, 11), Rect.fromLTWH(18.3, 18.3, 33, 33)),
      (Rect.fromLTWH(48, 48, 44, 44), Rect.fromLTWH(48, 48, 250, 188)),
    ])
      for (final (pose, face) in _everyBlur(ratio, button: button, menu: menu))
        () => _drawnAndRead(
          ((menu.right + 18) * ratio).ceil(),
          (canvas) => _drawFace(
            canvas..scale(ratio),
            pose,
            face,
            ink,
            menu.size,
            ratio,
            shader,
          ),
        ),
  ];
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
    _drawFace(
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
      _drawFace(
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

  @override
  bool shouldRepaint(DropInkPainter oldPainter) => true;
}

void _drawFace(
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
    _writeDrop(shader, pose, face, place, ratio);
    shader.setImageSampler(0, image, filterQuality: FilterQuality.medium);
    canvas.drawRect(area, Paint()..shader = shader);
  }
  if (soft) canvas.restore();
}

void _writeDrop(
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
