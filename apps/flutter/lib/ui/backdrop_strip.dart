import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';

abstract class StripLayer extends ContainerLayer {
  static bool used = kIsWasm && !ui.ImageFilter.isShaderFilterSupported;
  static int taken = 0, pixels = 0;
  static bool _taking = false;

  ui.Picture? _painted;
  ui.Image? _behind, _softened;
  List<ui.Picture> _flattened = const [];
  Rect _area = Rect.zero;
  List<Object?> _seen = const [], _placed = const [];

  void addStrip(
    ui.SceneBuilder builder, {
    required List<ContainerLayer> above,
    required Matrix4 screen,
    required Rect area,
    required ui.FragmentShader shader,
    required List<Object?> described,
    required List<(RSuperellipse, double)> soft,
    required void Function(Offset corner) write,
  }) {
    if (!_taking) _paint(above, screen, area, shader, described, soft, write);
    if (_painted case final picture?) builder.addPicture(Offset.zero, picture);
  }

  void _paint(
    List<ContainerLayer> above,
    Matrix4 screen,
    Rect area,
    ui.FragmentShader shader,
    List<Object?> described,
    List<(RSuperellipse, double)> soft,
    void Function(Offset corner) write,
  ) {
    final view = RendererBinding.instance.platformDispatcher.implicitView;
    final box = view == null
        ? area
        : area.intersect(Offset.zero & view.physicalSize);
    if (box.isEmpty) return _forget();
    final whole = Rect.fromLTRB(
      box.left.floorToDouble(),
      box.top.floorToDouble(),
      box.right.ceilToDouble(),
      box.bottom.ceilToDouble(),
    );
    final image = _current(above, whole);
    final placed = [image, screen, ...described];
    if (_painted != null && listEquals(placed, _placed)) return;
    _forget();
    _placed = placed;
    write(whole.topLeft);
    final softened = soft.isEmpty
        ? null
        : _soften(image, screen, whole.topLeft, soft);
    shader
      ..setFloat(0, whole.width)
      ..setFloat(1, whole.height)
      ..setImageSampler(
        0,
        softened ?? image,
        filterQuality: ui.FilterQuality.low,
      );
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder)
      ..transform(Matrix4.inverted(screen).storage)
      ..translate(whole.left, whole.top)
      ..drawRect(
        Offset.zero & whole.size,
        ui.Paint()
          ..shader = shader
          ..isAntiAlias = false,
      );
    _painted = recorder.endRecording();
    _softened = softened;
  }

  static ui.Image _soften(
    ui.Image image,
    Matrix4 screen,
    Offset corner,
    List<(RSuperellipse, double)> soft,
  ) {
    final values = screen.storage;
    final scale = math.sqrt(values[0] * values[0] + values[1] * values[1]);
    final recorder = ui.PictureRecorder();
    final canvas = ui.Canvas(recorder)
      ..drawImage(image, Offset.zero, ui.Paint());
    final onStrip = Matrix4.translationValues(-corner.dx, -corner.dy, 0)
      ..multiply(screen);
    for (final (outline, blur) in soft) {
      canvas
        ..save()
        ..transform(onStrip.storage)
        ..clipRSuperellipse(outline)
        ..transform(Matrix4.inverted(onStrip).storage)
        ..drawImage(
          image,
          Offset.zero,
          ui.Paint()
            ..imageFilter = ui.ImageFilter.blur(
              sigmaX: blur * scale,
              sigmaY: blur * scale,
              tileMode: TileMode.clamp,
            ),
        )
        ..restore();
    }
    final picture = recorder.endRecording();
    try {
      return picture.toImageSync(image.width, image.height);
    } finally {
      picture.dispose();
    }
  }

  void _forget() {
    _painted?.dispose();
    _painted = null;
    _softened?.dispose();
    _softened = null;
    _placed = const [];
  }

  void _release() {
    _behind?.dispose();
    _behind = null;
    for (final picture in _flattened) {
      picture.dispose();
    }
    _flattened = const [];
  }

  @override
  void dispose() {
    _forget();
    _release();
    super.dispose();
  }

  ui.Image _current(List<ContainerLayer> above, Rect area) {
    final seen = _sources(above);
    final kept = _behind;
    if (kept != null && area == _area && listEquals(seen, _seen)) return kept;
    final (image, flattened) = _take(above, area);
    taken++;
    pixels += image.width * image.height;
    _release();
    _behind = image;
    _flattened = flattened;
    _area = area;
    _seen = seen;
    return image;
  }

  static Object? _cut(ContainerLayer layer) => switch (layer) {
    ClipRectLayer(:final clipRect) => clipRect,
    ClipRRectLayer(:final clipRRect) => clipRRect,
    ClipRSuperellipseLayer(:final clipRSuperellipse) => clipRSuperellipse,
    ClipPathLayer(:final clipPath) => clipPath,
    _ => null,
  };

  static Matrix4 _step(ContainerLayer from, Layer to) {
    final step = Matrix4.identity();
    from.applyTransform(to, step);
    return step;
  }

  static bool _hasStrip(ContainerLayer layer) {
    for (var at = layer.firstChild; at != null; at = at.nextSibling) {
      if (at is StripLayer || at is ContainerLayer && _hasStrip(at)) {
        return true;
      }
    }
    return false;
  }

  List<Object?> _sources(List<ContainerLayer> above) {
    final found = <Object?>[];
    void add(Layer at) {
      if (at is StripLayer) {
        found.add(at._painted);
      } else if (at is PictureLayer) {
        found.add(at.picture ?? at);
      } else if (at is! ContainerLayer) {
        found.add(Object());
      } else if (at.engineLayer != null && !_hasStrip(at)) {
        found.add(at.engineLayer);
      } else {
        found.add(_cut(at));
        if (at.firstChild case final first?) found.add(_step(at, first));
        for (
          var child = at.firstChild;
          child != null;
          child = child.nextSibling
        ) {
          add(child);
        }
      }
    }

    for (var i = 0; i < above.length; i++) {
      final next = i + 1 < above.length ? above[i + 1] : this;
      found.add(_step(above[i], next));
      found.add(_cut(above[i]));
      for (
        var child = above[i].firstChild;
        child != null && child != next;
        child = child.nextSibling
      ) {
        add(child);
      }
    }
    return found;
  }

  (ui.Image, List<ui.Picture>) _take(List<ContainerLayer> above, Rect area) {
    final builder = ui.SceneBuilder();
    final opened = <ui.EngineLayer>[
      builder.pushTransform(
        Matrix4.translationValues(-area.left, -area.top, 0).storage,
      ),
    ];
    _taking = true;
    for (var i = 0; i < above.length; i++) {
      final next = i + 1 < above.length ? above[i + 1] : this;
      final cut = switch (above[i]) {
        ClipRectLayer(:final clipRect?) => builder.pushClipRect(clipRect),
        ClipRRectLayer(:final clipRRect?, :final clipBehavior) =>
          builder.pushClipRRect(clipRRect, clipBehavior: clipBehavior),
        ClipRSuperellipseLayer(
          :final clipRSuperellipse?,
          :final clipBehavior,
        ) =>
          builder.pushClipRSuperellipse(
            clipRSuperellipse,
            clipBehavior: clipBehavior,
          ),
        ClipPathLayer(:final clipPath?) => builder.pushClipPath(clipPath),
        _ => null,
      };
      if (cut != null) opened.add(cut);
      opened.add(builder.pushTransform(_step(above[i], next).storage));
      for (
        var child = above[i].firstChild;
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
      _taking = false;
    }
  }

  void _again(Layer layer, ui.SceneBuilder builder) {
    if (layer is! ContainerLayer || layer is StripLayer) {
      layer.addToScene(builder);
    } else if (layer.engineLayer case final kept?) {
      builder.addRetained(kept);
    } else {
      for (var at = layer.firstChild; at != null; at = at.nextSibling) {
        _again(at, builder);
      }
    }
  }
}
