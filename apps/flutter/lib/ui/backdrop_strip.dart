import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';

abstract class StripLayer extends ContainerLayer {
  static bool used = kIsWasm && !ui.ImageFilter.isShaderFilterSupported;
  static int taken = 0, pixels = 0, flat = 0;
  static bool _taking = false;
  static const _reach = 2.5;

  ui.Picture? _painted;
  ui.Image? _behind, _softened, _softenedFrom, _flat;
  double _softenedBy = 0;
  List<ui.Picture> _flattened = const [];
  Rect _area = Rect.zero;
  List<Object?> _seen = const [], _placed = const [];

  void addStrip(
    ui.SceneBuilder builder, {
    required List<ContainerLayer> above,
    required Matrix4 screen,
    required Rect within,
    required Rect area,
    required StripLayer? beside,
    required double softens,
    required ui.FragmentShader shader,
    required List<Object?> described,
    required void Function(Offset corner) write,
  }) {
    if (!_taking) {
      final view = RendererBinding.instance.platformDispatcher.implicitView;
      final open = view == null
          ? within
          : within.intersect(Offset.zero & view.physicalSize);
      _paint(
        above: above,
        screen: screen,
        shown: _whole(area.intersect(open)),
        read: _whole(area.inflate(softens * _reach).intersect(open)),
        beside: beside,
        softens: softens,
        shader: shader,
        described: described,
        write: write,
      );
    }
    if (_painted case final picture?) builder.addPicture(Offset.zero, picture);
  }

  static Rect _whole(Rect box) => box.isEmpty
      ? Rect.zero
      : Rect.fromLTRB(
          box.left.floorToDouble(),
          box.top.floorToDouble(),
          box.right.ceilToDouble(),
          box.bottom.ceilToDouble(),
        );

  void _paint({
    required List<ContainerLayer> above,
    required Matrix4 screen,
    required Rect shown,
    required Rect read,
    required StripLayer? beside,
    required double softens,
    required ui.FragmentShader shader,
    required List<Object?> described,
    required void Function(Offset corner) write,
  }) {
    if (shown.isEmpty) return _forget();
    final image = beside?._behind ?? _current(above, read);
    final from = beside?._behind == null ? _area : beside!._area;
    final cut = _crossed(above, shown);
    final placed = [image, from, shown, screen, softens, cut, ...described];
    if (_painted != null && listEquals(placed, _placed)) return;
    final softened = softens <= 0
        ? null
        : _softened != null && image == _softenedFrom && softens == _softenedBy
        ? _softened
        : _soften(image, softens);
    if (softened != _softened) _softened?.dispose();
    _softened = softened;
    _softenedFrom = image;
    _softenedBy = softens;
    _painted?.dispose();
    _placed = placed;
    write(from.topLeft);
    shader
      ..setFloat(0, from.width)
      ..setFloat(1, from.height)
      ..setImageSampler(
        0,
        softened ?? image,
        filterQuality: ui.FilterQuality.low,
      );
    void draw(ui.Canvas canvas) => canvas.drawRect(
      shown.shift(-from.topLeft),
      ui.Paint()
        ..shader = shader
        ..isAntiAlias = false,
    );
    _flat?.dispose();
    final flat = _flat = cut ? _flatten(shown, from.topLeft, draw) : null;
    final recorder = ui.PictureRecorder();
    final canvas = ui.Canvas(recorder)
      ..transform(Matrix4.inverted(screen).storage);
    if (flat == null) {
      draw(canvas..translate(from.left, from.top));
    } else {
      canvas.drawImage(flat, shown.topLeft, ui.Paint());
    }
    _painted = recorder.endRecording();
  }

  static ui.Image _flatten(
    Rect shown,
    Offset corner,
    void Function(ui.Canvas canvas) draw,
  ) {
    flat++;
    final recorder = ui.PictureRecorder();
    draw(
      ui.Canvas(recorder)
        ..translate(corner.dx - shown.left, corner.dy - shown.top),
    );
    final picture = recorder.endRecording();
    try {
      return picture.toImageSync(shown.width.toInt(), shown.height.toInt());
    } finally {
      picture.dispose();
    }
  }

  bool _crossed(List<ContainerLayer> above, Rect shown) {
    final area = shown.deflate(.0005);
    final corners = [
      area.topLeft,
      area.topRight,
      area.bottomLeft,
      area.bottomRight,
    ];
    final matrix = Matrix4.identity();
    for (var i = 0; i < above.length; i++) {
      final holds = switch (above[i]) {
        ClipRRectLayer(:final clipRRect?) => clipRRect.contains,
        ClipRSuperellipseLayer(:final clipRSuperellipse?) =>
          clipRSuperellipse.contains,
        ClipPathLayer(:final clipPath?) => clipPath.contains,
        _ => null,
      };
      if (holds != null) {
        final back = Matrix4.tryInvert(matrix);
        if (back == null ||
            corners.any(
              (corner) => !holds(MatrixUtils.transformPoint(back, corner)),
            )) {
          return true;
        }
      }
      above[i].applyTransform(
        i + 1 < above.length ? above[i + 1] : this,
        matrix,
      );
    }
    return false;
  }

  static ui.Image _soften(ui.Image image, double blur) {
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder).drawImage(
      image,
      Offset.zero,
      ui.Paint()
        ..imageFilter = ui.ImageFilter.blur(
          sigmaX: blur,
          sigmaY: blur,
          tileMode: TileMode.clamp,
        ),
    );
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
    _flat?.dispose();
    _flat = null;
    _softened?.dispose();
    _softened = null;
    _softenedFrom = null;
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
