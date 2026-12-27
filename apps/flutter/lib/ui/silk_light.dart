import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'cover_tint.dart';

class SilkLight extends StatefulWidget {
  const SilkLight(
    this.colors, {
    required this.canvas,
    this.strength = 1,
    this.still = false,
    super.key,
  });
  final CoverTint colors;
  final Color canvas;
  final double strength;
  final bool still;

  static const settles = Duration(seconds: 14);

  @override
  State<SilkLight> createState() => _SilkLightState();
}

class _SilkLightState extends State<SilkLight>
    with SingleTickerProviderStateMixin {
  static ui.FragmentProgram? _program;
  static Future<void>? _loading;
  static double _drift = 21;
  late final Ticker _ticker = createTicker(_tick);
  final _moment = ValueNotifier<double>(_drift);
  ui.FragmentShader? _shader;
  final _picture = _SilkPicture();
  Duration _last = Duration.zero;

  static Future<void> _load() async {
    try {
      _program = await ui.FragmentProgram.fromAsset('shaders/silk.frag');
    } on Object catch (error) {
      debugPrint('Silk light unavailable. Using a plain glow. $error');
    }
  }

  @override
  void initState() {
    super.initState();
    if (_program == null) {
      unawaited(
        (_loading ??= _load()).then((_) {
          if (mounted) setState(_take);
        }),
      );
    } else {
      _take();
    }
  }

  void _take() => _shader ??= _program?.fragmentShader();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _wake();
  }

  @override
  void didUpdateWidget(SilkLight old) {
    super.didUpdateWidget(old);
    if (old.strength != widget.strength ||
        old.colors.start != widget.colors.start) {
      _wake();
    }
  }

  void _wake() {
    _ticker.stop();
    _last = Duration.zero;
    if (!widget.still && !MediaQuery.disableAnimationsOf(context)) {
      unawaited(_ticker.start());
    }
  }

  void _tick(Duration now) {
    if (now >= SilkLight.settles) return _ticker.stop();
    final step = (now - _last).inMicroseconds / 1e6;
    if (step < 1 / 31) return;
    _last = now;
    final left = 1 - now.inMilliseconds / SilkLight.settles.inMilliseconds;
    _drift += step * math.sin(left * math.pi / 2);
    _moment.value = _drift;
  }

  @override
  void dispose() {
    _ticker.dispose();
    _moment.dispose();
    _picture.dispose();
    _shader?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(end: widget.strength),
    duration: widget.still || MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 700),
    curve: Curves.easeOutCubic,
    builder: (context, strength, _) => RepaintBoundary(
      child: CustomPaint(
        size: Size.infinite,
        painter: _SilkPainter(
          _shader,
          _moment,
          widget.colors,
          widget.canvas,
          strength,
          widget.still ? _picture : null,
        ),
      ),
    ),
  );
}

class _SilkPicture {
  static const _share = 1 / 8;
  ui.Image? _image;
  List<double> _values = const [];

  ui.Image of(ui.FragmentShader light, List<double> values) {
    final image = _image;
    if (image != null && listEquals(_values, values)) return image;
    image?.dispose();
    final width = (values[0] * _share).ceil();
    final height = (values[1] * _share).ceil();
    light
      ..setFloat(0, width.toDouble())
      ..setFloat(1, height.toDouble());
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(
      Offset.zero & Size(width.toDouble(), height.toDouble()),
      Paint()..shader = light,
    );
    final drawn = recorder.endRecording();
    _values = values;
    _image = drawn.toImageSync(width, height);
    drawn.dispose();
    return _image!;
  }

  void dispose() => _image?.dispose();
}

class _SilkPainter extends CustomPainter {
  _SilkPainter(
    this.shader,
    this.moment,
    this.colors,
    this.canvasColor,
    this.strength,
    this.picture,
  ) : super(repaint: moment);
  final ui.FragmentShader? shader;
  final ValueNotifier<double> moment;
  final CoverTint colors;
  final Color canvasColor;
  final double strength;
  final _SilkPicture? picture;

  @override
  void paint(Canvas canvas, Size size) {
    final whole = Offset.zero & size;
    canvas.drawRect(whole, Paint()..color = canvasColor);
    final reach = Size(size.width, size.height * .76);
    final light = shader;
    if (light == null) {
      for (final (color, at) in [
        (colors.start, const Offset(.2, .12)),
        (colors.end, const Offset(.9, .06)),
      ]) {
        canvas.drawRect(
          whole,
          Paint()
            ..shader = ui.Gradient.radial(
              at.scale(size.width, size.height),
              size.width,
              [
                color.withValues(alpha: .5 * strength),
                color.withValues(alpha: 0),
              ],
            ),
        );
      }
      return;
    }
    final values = [
      reach.width,
      reach.height,
      moment.value,
      strength,
      for (final color in [colors.start, colors.end, canvasColor]) ...[
        color.r,
        color.g,
        color.b,
      ],
      picture == null ? 1.0 : 0.0,
    ];
    for (final (i, value) in values.indexed) {
      light.setFloat(i, value);
    }
    if (picture case final still? when !reach.isEmpty) {
      final image = still.of(light, values);
      canvas.drawImageRect(
        image,
        Offset.zero & Size(image.width.toDouble(), image.height.toDouble()),
        Offset.zero & reach,
        Paint()..filterQuality = FilterQuality.medium,
      );
      return;
    }
    canvas.drawRect(Offset.zero & reach, Paint()..shader = light);
  }

  @override
  bool shouldRepaint(_SilkPainter old) =>
      old.shader != shader ||
      old.picture != picture ||
      old.strength != strength ||
      old.canvasColor != canvasColor ||
      old.colors.start != colors.start ||
      old.colors.end != colors.end;
}
