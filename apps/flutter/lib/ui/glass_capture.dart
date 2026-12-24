import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'glass_layer.dart';
import 'glass_look.dart';

class CaptureGlass {
  CaptureGlass._();

  static final program = ValueNotifier<ui.FragmentProgram?>(null);
  static int captures = 0;
  static int capturedPixels = 0;
  static final spent = Stopwatch();

  static Future<void> prepare() async {
    program.value ??= await ui.FragmentProgram.fromAsset('shaders/glass.frag');
  }
}

class CapturedGlassPane extends SingleChildRenderObjectWidget {
  const CapturedGlassPane({
    required this.shapes,
    required this.look,
    super.child,
    super.key,
  });

  final List<GlassShape> Function(Size size) shapes;
  final GlassLook look;

  @override
  RenderCapturedGlass createRenderObject(BuildContext context) =>
      RenderCapturedGlass(shapes, look, View.of(context));

  @override
  void updateRenderObject(
    BuildContext context,
    RenderCapturedGlass renderObject,
  ) => renderObject.update(shapes, look, View.of(context));
}

class RenderCapturedGlass extends RenderProxyBox {
  RenderCapturedGlass(this._shapes, this._look, this._view);

  List<GlassShape> Function(Size size) _shapes;
  GlassLook _look;
  ui.FlutterView _view;
  final _layer = LayerHandle<CapturedGlassLayer>();

  void update(
    List<GlassShape> Function(Size size) shapes,
    GlassLook look,
    ui.FlutterView view,
  ) {
    _shapes = shapes;
    _look = look;
    _view = view;
    markNeedsPaint();
  }

  @override
  bool get alwaysNeedsCompositing => true;

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    CaptureGlass.program.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    CaptureGlass.program.removeListener(markNeedsPaint);
    super.detach();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final program = CaptureGlass.program.value;
    if (program != null) {
      final layer = _layer.layer ??= CapturedGlassLayer(program);
      layer
        ..look = _look
        ..shapes = _shapes(size)
        ..origin = offset
        ..screen = _view.physicalSize;
      context.addLayer(layer);
    }
    super.paint(context, offset);
  }

  @override
  void dispose() {
    _layer.layer = null;
    super.dispose();
  }
}

class CapturedGlassLayer extends Layer {
  CapturedGlassLayer(this.program);

  final ui.FragmentProgram program;
  late final _shader = program.fragmentShader();
  ui.Picture? _picture;
  ui.Image? _behind;
  List<ui.Picture> _flattened = const [];
  Rect _area = Rect.zero;
  List<Object> _seen = const [], _placed = const [];
  static bool _capturing = false;

  late GlassLook look;
  late List<GlassShape> shapes;
  Offset origin = Offset.zero;
  Size screen = Size.zero;

  @override
  bool get alwaysNeedsAddToScene => true;

  @override
  void addToScene(ui.SceneBuilder builder) {
    if (!_capturing) _draw();
    if (_picture case final picture?) builder.addPicture(Offset.zero, picture);
  }

  List<ContainerLayer> get _above {
    final chain = <ContainerLayer>[];
    for (var at = parent; at != null; at = at.parent) {
      chain.add(at);
    }
    return chain.reversed.toList();
  }

  void _clear() {
    _picture?.dispose();
    _picture = null;
    _placed = const [];
  }

  void _draw() {
    if (shapes.isEmpty) return _clear();
    final chain = _above;
    final toCanvas = Matrix4.identity();
    for (var i = 0; i < chain.length; i++) {
      chain[i].applyTransform(
        i + 1 < chain.length ? chain[i + 1] : this,
        toCanvas,
      );
    }
    final values = toCanvas.storage;
    final scale = math.sqrt(values[0] * values[0] + values[1] * values[1]);
    if (scale <= 0 || !scale.isFinite) return _clear();

    final around = shapes
        .skip(1)
        .fold(shapes.first.box, (all, next) => all.expandToInclude(next.box))
        .shift(origin);
    final drawn = _whole(toCanvas, look.reach(around));
    final read = _whole(toCanvas, around.inflate(look.softness + 2));
    if (drawn.isEmpty || read.isEmpty) return _clear();

    final image = _current(chain, read);
    final placed = <Object>[
      image,
      toCanvas,
      identityHashCode(look),
      origin,
      drawn,
      for (final shape in shapes) ...[shape.box, shape.radius, shape.presence],
    ];
    if (_picture != null && listEquals(placed, _placed)) return;
    _clear();
    _placed = placed;

    _describe(toCanvas, scale, read);
    _shader.setImageSampler(0, image, filterQuality: ui.FilterQuality.low);
    _shader
      ..setFloat(0, read.width)
      ..setFloat(1, read.height);

    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder)
      ..transform(Matrix4.inverted(toCanvas).storage)
      ..translate(read.left, read.top)
      ..drawRect(
        drawn.shift(-read.topLeft),
        ui.Paint()
          ..shader = _shader
          ..isAntiAlias = false,
      );
    _picture = recorder.endRecording();
  }

  ui.Image _current(List<ContainerLayer> chain, Rect area) {
    final seen = _sources(chain);
    final kept = _behind;
    if (kept != null && area == _area && listEquals(seen, _seen)) return kept;
    CaptureGlass.spent.start();
    final (image, flattened) = _capture(chain, area);
    CaptureGlass.spent.stop();
    CaptureGlass.captures++;
    CaptureGlass.capturedPixels += image.width * image.height;
    _release();
    _behind = image;
    _flattened = flattened;
    _area = area;
    _seen = seen;
    return image;
  }

  void _release() {
    _behind?.dispose();
    _behind = null;
    for (final picture in _flattened) {
      picture.dispose();
    }
    _flattened = const [];
  }

  List<Object> _sources(List<ContainerLayer> chain) {
    final found = <Object>[];
    void add(Layer layer) {
      if (layer is PictureLayer) {
        found.add(layer.picture ?? layer);
      } else if (layer is CapturedGlassLayer) {
        found.add(layer._picture ?? layer);
      } else if (layer is! ContainerLayer) {
        found.add(Object());
      } else if (layer.engineLayer case final kept?) {
        found.add(kept);
      } else {
        for (var at = layer.firstChild; at != null; at = at.nextSibling) {
          add(at);
        }
      }
    }

    for (var i = 0; i < chain.length; i++) {
      final container = chain[i];
      final next = i + 1 < chain.length ? chain[i + 1] : this;
      final step = Matrix4.identity();
      container.applyTransform(next, step);
      found.add(step);
      if (container is ClipRectLayer) found.add(container.clipRect!);
      for (
        var child = container.firstChild;
        child != null && child != next;
        child = child.nextSibling
      ) {
        add(child);
      }
    }
    return found;
  }

  Rect _whole(Matrix4 toCanvas, Rect area) {
    final box = MatrixUtils.transformRect(
      toCanvas,
      area,
    ).intersect(Offset.zero & screen);
    return Rect.fromLTRB(
      box.left.floorToDouble(),
      box.top.floorToDouble(),
      box.right.ceilToDouble(),
      box.bottom.ceilToDouble(),
    );
  }

  (ui.Image, List<ui.Picture>) _capture(List<ContainerLayer> chain, Rect area) {
    final opened = <ui.EngineLayer>[];
    final builder = ui.SceneBuilder();
    _capturing = true;
    opened.add(
      builder.pushTransform(
        Matrix4.translationValues(-area.left, -area.top, 0).storage,
      ),
    );
    for (var i = 0; i < chain.length; i++) {
      final container = chain[i];
      final next = i + 1 < chain.length ? chain[i + 1] : this;
      final step = Matrix4.identity();
      container.applyTransform(next, step);
      if (container is ClipRectLayer && container.clipRect != null) {
        opened.add(builder.pushClipRect(container.clipRect!));
      }
      opened.add(builder.pushTransform(step.storage));
      for (
        var child = container.firstChild;
        child != null && child != next;
        child = child.nextSibling
      ) {
        _again(child, builder);
      }
    }
    for (var i = 0; i < opened.length; i++) {
      builder.pop();
    }
    final scene = builder.build();
    final announce = ui.Picture.onCreate;
    final flattened = <ui.Picture>[];
    ui.Picture.onCreate = (picture) {
      announce?.call(picture);
      flattened.add(picture);
    };
    try {
      return (
        scene.toImageSync(area.width.toInt(), area.height.toInt()),
        flattened,
      );
    } finally {
      ui.Picture.onCreate = announce;
      scene.dispose();
      for (final layer in opened) {
        layer.dispose();
      }
      _capturing = false;
    }
  }

  void _again(Layer layer, ui.SceneBuilder builder) {
    if (layer is! ContainerLayer) {
      layer.addToScene(builder);
      return;
    }
    if (layer.engineLayer case final kept?) {
      builder.addRetained(kept);
      return;
    }
    for (var at = layer.firstChild; at != null; at = at.nextSibling) {
      _again(at, builder);
    }
  }

  void _describe(Matrix4 toCanvas, double scale, Rect area) {
    Offset place(Offset point) =>
        (MatrixUtils.transformPoint(toCanvas, point + origin) - area.topLeft) /
        scale;
    var at = 2;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        _shader.setFloat(at++, value);
      }
    }

    put(look.body, look.gain, look.room, look.pale ? 1 : 0);
    put(look.bend, GlassLook.band, look.softness, look.color);
    put(look.shade, GlassLook.shadeDrop, GlassLook.shadeSpread, look.hairline);
    put(look.rim, GlassLook.rimWidth, look.shine, 0);
    put(0, 0, 70, 0);
    put(scale, shapes.length.toDouble(), 0, 1);
    for (var i = 0; i < GlassBend.most; i++) {
      if (i >= shapes.length) {
        put(0, 0, 0, 0);
        continue;
      }
      final box = shapes[i].box;
      final center = place(box.center);
      put(center.dx, center.dy, box.width / 2, box.height / 2);
    }
    for (var i = 0; i < GlassBend.most; i++) {
      final shape = i < shapes.length ? shapes[i] : null;
      final (reach, curve) = shape?.corner ?? (0.0, 2.0);
      put(shape?.radius ?? 0, shape?.presence ?? 0, reach, curve);
    }
  }

  @override
  void dispose() {
    _picture?.dispose();
    _release();
    _shader.dispose();
    super.dispose();
  }

  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) => false;
}
