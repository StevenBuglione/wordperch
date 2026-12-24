import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'cover_tint.dart';

class SilkLight extends StatefulWidget {
  const SilkLight(
    this.colors, {
    required this.canvas,
    this.strength = 1,
    super.key,
  });
  final CoverTint colors;
  final Color canvas;
  final double strength;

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
    if (!MediaQuery.disableAnimationsOf(context)) unawaited(_ticker.start());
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
    _shader?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(end: widget.strength),
    duration: MediaQuery.disableAnimationsOf(context)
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
        ),
      ),
    ),
  );
}

class _SilkPainter extends CustomPainter {
  _SilkPainter(
    this.shader,
    this.moment,
    this.colors,
    this.canvasColor,
    this.strength,
  ) : super(repaint: moment);
  final ui.FragmentShader? shader;
  final ValueNotifier<double> moment;
  final CoverTint colors;
  final Color canvasColor;
  final double strength;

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
    ];
    for (final (i, value) in values.indexed) {
      light.setFloat(i, value);
    }
    canvas.drawRect(Offset.zero & reach, Paint()..shader = light);
  }

  @override
  bool shouldRepaint(_SilkPainter old) =>
      old.shader != shader ||
      old.strength != strength ||
      old.canvasColor != canvasColor ||
      old.colors.start != colors.start ||
      old.colors.end != colors.end;
}
