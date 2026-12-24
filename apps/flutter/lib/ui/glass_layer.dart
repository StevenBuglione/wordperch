import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import 'backdrop_strip.dart';
import 'glass_look.dart';
import 'rehearses.dart' if (dart.library.js_interop) 'rehearses_web.dart';

class GlassShape {
  const GlassShape(
    this.box,
    this.radius, {
    this.presence = 1,
    this.frost = 1,
    this.body,
  });
  final Rect box;
  final double radius, presence, frost;
  final double? body;

  double get largeness => body ?? GlassTone.largeness(box.shortestSide);

  (double, double) get corner {
    if (radius <= 0) return (0, 2);
    final reach = math.min(radius * 1.5, box.shortestSide / 2);
    if (reach <= radius) return (radius, 2);
    final cut = (1 - math.sqrt1_2) * radius / reach;
    return (reach, -math.ln2 / math.log(1 - cut));
  }

  RSuperellipse outline(Offset at, {double by = 0}) =>
      RSuperellipse.fromRectAndRadius(
        box.shift(at).deflate(by),
        Radius.circular(math.max(0, radius - by)),
      );
}

typedef Rehearsal =
    Future<List<AsyncCallback>> Function(ui.FragmentProgram program);

class ShaderSource extends ValueNotifier<ui.FragmentProgram?> {
  ShaderSource(
    this.asset, {
    this.strips = false,
    this.canvas = false,
    this.rehearse,
  }) : super(null);
  static bool rehearses = rehearsesShaders;
  final Rehearsal? rehearse;
  final String asset;
  final bool strips, canvas;
  final _steps = <AsyncCallback>[];
  Future<void>? _loading, _opening, _stepping;
  bool _asked = false, led = false;

  int get left => _steps.length;

  bool get supported =>
      canvas ||
      ui.ImageFilter.isShaderFilterSupported ||
      strips && StripLayer.used;

  void prepare() {
    if (_asked || !supported) return;
    _asked = true;
    unawaited(_prepareQuietly());
  }

  Future<int> makeReady({Duration? within}) async {
    final since = Stopwatch()..start();
    await _open();
    while (left > 0 && (within == null || since.elapsed < within)) {
      await _step();
    }
    return left;
  }

  Future<void> _prepareQuietly() async {
    await _load();
    if (!kIsWeb || rehearse == null) {
      await makeReady();
      return;
    }
    await WidgetsBinding.instance.waitUntilFirstFrameRasterized;
    await _open();
    while (left > 0 && !led) {
      await SchedulerBinding.instance.scheduleTask(() {}, Priority.idle);
      if (left > 0 && !led) await _step();
    }
  }

  Future<void> _step() => _stepping ??= _attempt(_steps.first).whenComplete(() {
    _steps.removeAt(0);
    _stepping = null;
  });

  Future<void> _load() => _loading ??= _attempt(
    () async => value = await ui.FragmentProgram.fromAsset(asset),
  );

  Future<void> _open() => _opening ??= _gather();

  Future<void> _gather() async {
    if (!supported) return;
    await _load();
    if (!rehearses) return;
    if ((value, rehearse) case (final program?, final rehearse?)) {
      await _attempt(() async => _steps.addAll(await rehearse(program)));
    }
  }

  Future<void> _attempt(Future<void> Function() step) async {
    try {
      await step();
    } on Object catch (error) {
      debugPrint('The shader $asset is unavailable. $error');
    }
  }
}

abstract final class GlassBend {
  static const most = 5;
  static final ready = ShaderSource('shaders/glass.frag', strips: true);
  static bool get supported => ready.supported;
  static void prepare() => ready.prepare();
}

class GlassTouch {
  const GlassTouch(this.place, this.strength);
  final Offset place;
  final double strength;
}

class ScreenPlace {
  const ScreenPlace(this._screen, this._corner, this.scale);
  final Matrix4 _screen;
  final Offset _corner;
  final double scale;

  Offset at(Offset point) =>
      (MatrixUtils.transformPoint(_screen, point) - _corner) / scale;
}

abstract class BackdropShaderLayer extends StripLayer {
  BackdropShaderLayer(this.program) {
    append(_filter);
  }

  final ui.FragmentProgram program;
  final _filter = BackdropFilterLayer();
  late final _shader = program.fragmentShader();
  BackdropKey? backdrop;

  Rect? get window => null;
  double get softens => 0;
  StripLayer? get beside => null;
  List<Object?> get described => [Object()];
  void write(ui.FragmentShader shader, ScreenPlace screen);

  @override
  bool get alwaysNeedsAddToScene => true;

  static Rect? _window(ContainerLayer layer) => switch (layer) {
    ClipRectLayer(:final clipRect) => clipRect,
    ClipRRectLayer(:final clipRRect) => clipRRect?.outerRect,
    ClipRSuperellipseLayer(:final clipRSuperellipse) =>
      clipRSuperellipse?.outerRect,
    ClipPathLayer(:final clipPath) => clipPath?.getBounds(),
    _ => null,
  };

  static bool _separate(ContainerLayer layer) => switch (layer) {
    OpacityLayer(:final alpha) => alpha != null && alpha > 0 && alpha < 255,
    ColorFilterLayer() || ImageFilterLayer() || ShaderMaskLayer() => true,
    _ => false,
  };

  (Matrix4, Offset?) _toCanvas() {
    final chain = <ContainerLayer>[this];
    for (var at = parent; at != null; at = at.parent) {
      chain.add(at);
    }
    final matrix = Matrix4.identity();
    Rect? seen;
    Offset? corner;
    for (var i = chain.length - 1; i > 0; i--) {
      if (_window(chain[i]) case final window?) {
        final box = MatrixUtils.transformRect(matrix, window);
        seen = seen?.intersect(box) ?? box;
      }
      if (_separate(chain[i])) {
        corner = seen == null
            ? Offset.zero
            : Offset(
                math.max(0, seen.left.floorToDouble()),
                math.max(0, seen.top.floorToDouble()),
              );
      }
      chain[i].applyTransform(chain[i - 1], matrix);
    }
    return (matrix, corner);
  }

  static ui.Picture _drawPin() {
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      const Rect.fromLTWH(0, 0, 1, 1),
      Paint()..color = const Color.from(alpha: .001, red: 0, green: 0, blue: 0),
    );
    return recorder.endRecording();
  }

  static final _faint = _drawPin();

  static void _pin(ui.SceneBuilder builder, Matrix4 screen, Offset corner) {
    final back = Matrix4.tryInvert(screen);
    if (back == null) return;
    builder.addPicture(MatrixUtils.transformPoint(back, corner), _faint);
  }

  @override
  void addToScene(ui.SceneBuilder builder) {
    final (screen, corner) = _toCanvas();
    final values = screen.storage;
    final scale = math.sqrt(values[0] * values[0] + values[1] * values[1]);
    if (scale <= 0 || !scale.isFinite) return;
    if (StripLayer.used) return _addStrip(builder, screen, scale);
    if (corner != null) _pin(builder, screen, corner);
    write(_shader, ScreenPlace(screen, corner ?? Offset.zero, scale));
    final drawn = ui.ImageFilter.shader(
      _shader,
      filterQuality: ui.FilterQuality.low,
    );
    final soft = softens;
    _filter
      ..backdropKey = backdrop
      ..filter = soft <= 0
          ? drawn
          : ui.ImageFilter.compose(
              outer: drawn,
              inner: ui.ImageFilter.blur(
                sigmaX: soft,
                sigmaY: soft,
                tileMode: ui.TileMode.clamp,
              ),
            );
    final cut = window;
    if (cut != null) builder.pushClipRect(cut, clipBehavior: Clip.hardEdge);
    addChildrenToScene(builder);
    if (cut != null) builder.pop();
  }

  void _addStrip(ui.SceneBuilder builder, Matrix4 screen, double scale) {
    final above = <ContainerLayer>[];
    for (var at = parent; at != null; at = at.parent) {
      above.insert(0, at);
    }
    final matrix = Matrix4.identity();
    Rect? seen;
    for (var i = 0; i < above.length; i++) {
      if (_window(above[i]) case final cut?) {
        final box = MatrixUtils.transformRect(matrix, cut);
        seen = seen?.intersect(box) ?? box;
      }
      above[i].applyTransform(
        i + 1 < above.length ? above[i + 1] : this,
        matrix,
      );
    }
    final cut = window;
    if (cut == null) return;
    final box = MatrixUtils.transformRect(screen, cut);
    addStrip(
      builder,
      above: above,
      screen: screen,
      within: seen ?? box,
      area: box,
      beside: beside,
      softens: softens * scale,
      shader: _shader,
      described: described,
      write: (corner) => write(_shader, ScreenPlace(screen, corner, scale)),
    );
  }

  @override
  void dispose() {
    _shader.dispose();
    super.dispose();
  }
}

enum GlassPass { wash, detail, whole }

class BentGlassLayer extends BackdropShaderLayer {
  BentGlassLayer(super.program, this.pass);

  static List<(GlassPass, (double, double)?)> passes(
    GlassLook look,
    List<GlassShape> shapes,
  ) {
    if (look.lens) return const [(GlassPass.whole, null)];
    final sizes = [for (final shape in shapes) shape.largeness];
    final least = sizes.reduce(math.min), most = sizes.reduce(math.max);
    final alike = look.small.fine == look.large.fine || most - least < .02;
    return [
      (GlassPass.wash, null),
      if (alike)
        (GlassPass.detail, null)
      else ...[
        (GlassPass.detail, (most, least)),
        (GlassPass.detail, (least, most)),
      ],
    ];
  }

  final GlassPass pass;
  (double, double)? sizes;
  late GlassLook look;
  late List<GlassShape> shapes;
  @override
  BentGlassLayer? beside;
  Offset origin = Offset.zero;
  double melt = 0;
  GlassTouch? touch;
  GlassShape? mark;

  @override
  Rect get window => look.reach(
    shapes
        .skip(1)
        .fold(
          shapes.first.box,
          (area, shape) => area.expandToInclude(shape.box),
        )
        .shift(origin),
  );

  @override
  double get softens {
    if (pass == GlassPass.whole) return 0;
    final of = pass == GlassPass.wash ? GlassTone.blurOf : GlassTone.fineOf;
    var most = 0.0;
    for (final shape in shapes) {
      final blur = of(look.small, look.large, sizes?.$2 ?? shape.largeness);
      most = math.max(most, shape.frost * blur);
    }
    return most;
  }

  @override
  List<Object?> get described => [
    pass,
    sizes,
    look,
    shapes,
    origin,
    melt,
    touch,
    mark,
  ];

  @override
  void write(ui.FragmentShader shader, ScreenPlace screen) {
    Offset place(Offset point) => screen.at(point + origin);
    var at = 2;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        shader.setFloat(at++, value);
      }
    }

    double on(bool yes) => yes ? 1 : 0;
    final (least, most) = sizes ?? (0.0, 0.0);
    put(screen.scale, shapes.length.toDouble(), melt, 1);
    put(
      on(pass == GlassPass.wash),
      on(pass != GlassPass.detail),
      look.large.shade,
      least,
    );
    put(look.bendShare, GlassForm.band, GlassForm.reachOfBend, most);
    put(
      GlassForm.shadeDrop,
      GlassForm.shadeInside,
      GlassForm.shadeOutside,
      look.small.shade,
    );
    final pressed = touch;
    final lit = pressed == null ? Offset.zero : place(pressed.place);
    put(lit.dx, lit.dy, 70, pressed?.strength ?? 0);
    put(GlassForm.rim, GlassForm.shine, 0, 0);
    final (over, fall) = look.pale
        ? (GlassForm.dayLineOver, GlassForm.dayLineFall)
        : (0.0, 0.0);
    put(GlassForm.line, over, fall, GlassForm.lineWidth);
    final chosen = mark;
    if (chosen == null) {
      for (var i = 0; i < 3; i++) {
        put(0, 0, 0, 0);
      }
    } else {
      final middle = place(chosen.box.center);
      final (reach, curve) = chosen.corner;
      final (gain, body, color) = look.mark;
      put(middle.dx, middle.dy, chosen.box.width / 2, chosen.box.height / 2);
      put(GlassForm.markBlur, 0, reach, curve);
      put(gain, body, color, chosen.presence);
    }
    void each(void Function(GlassShape shape) write) {
      for (var i = 0; i < GlassBend.most; i++) {
        i < shapes.length ? write(shapes[i]) : put(0, 0, 0, 0);
      }
    }

    each((shape) {
      final center = place(shape.box.center);
      put(center.dx, center.dy, shape.box.width / 2, shape.box.height / 2);
    });
    each((shape) {
      final (reach, curve) = shape.corner;
      final share = shape.largeness;
      put(share, shape.presence, reach, curve);
    });
    void both((double, double, double, double) Function(GlassTone tone) of) {
      for (final tone in [look.small, look.large]) {
        final (a, b, c, d) = of(tone);
        put(a, b, c, d);
      }
    }

    both((tone) => tone.wash);
    both((tone) => tone.tint);
    both((tone) => tone.cover);
    both((tone) => tone.detail);
  }
}
