import 'package:material_ui/material_ui.dart';

import '../cards/models.dart';
import '../cards/shell.dart';
import '../motion.dart';
import 'scene_painter.dart';
import 'spec.dart';
import 'things.dart';

class SceneView extends StatelessWidget {
  const SceneView(this.scene, {this.step = 0, super.key});
  final Object? scene;
  final int step;

  @override
  Widget build(BuildContext context) {
    final spec = SceneSpec.of(scene);
    return ClipRect(
      child: RepaintBoundary(
        child: TweenAnimationBuilder<double>(
          tween: Tween(end: step.toDouble()),
          duration: motion(context, 900),
          curve: Curves.easeInOut,
          builder: (context, at, _) => Ambient(
            seconds: 24,
            builder: (context, turn, _) => CustomPaint(
              size: Size.infinite,
              painter: ScenePainter(spec, at, turn),
            ),
          ),
        ),
      ),
    );
  }
}

class ThingIcon extends StatelessWidget {
  const ThingIcon(this.kind, {this.color, this.parts = const [], super.key});
  final String kind;
  final List<Fields> parts;
  final Color? color;
  @override
  Widget build(BuildContext context) => CustomPaint(
    size: Size.infinite,
    painter: _Icon(kind, color, [
      for (final p in parts) (p.text('tone', 'a'), p.text('d')),
    ]),
  );
}

class _Icon extends CustomPainter {
  _Icon(this.kind, this.color, this.parts);
  final String kind;
  final List<(String, String)> parts;
  final Color? color;
  @override
  void paint(Canvas canvas, Size size) {
    final base = looks[kind] ?? looks['letter']!;
    final look = parts.isEmpty ? base : Look(1, base.color, parts);
    final box = lookBounds(look);
    final scale = size.shortestSide * .76 / box.longestSide;
    canvas
      ..save()
      ..translate(size.width / 2, size.height / 2)
      ..scale(scale)
      ..translate(-box.center.dx, -box.center.dy);
    paintParts(canvas, look.parts, color ?? Color(look.color), null);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_Icon old) => old.kind != kind || old.color != color;
}
