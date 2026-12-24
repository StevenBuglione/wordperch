import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../ui/cover_tint.dart';
import '../../ui/notebook/visuals/look.dart';

class SampleGround extends StatelessWidget {
  const SampleGround(this.look, this.tint, {super.key});
  final NotebookLook look;
  final CoverTint tint;

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(size: Size.infinite, painter: _Ground(look, tint)),
  );
}

class _Ground extends CustomPainter {
  const _Ground(this.look, this.tint);
  final NotebookLook look;
  final CoverTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawColor(look.canvas, BlendMode.src);
    void pool(Color color, Offset at, double reach, double strength) {
      final own = HSLColor.fromColor(color);
      final light = own.withLightness(look.paper ? .72 : .40).toColor();
      canvas.drawRect(
        Offset.zero & size,
        Paint()
          ..shader = ui.Gradient.radial(
            Offset(at.dx * size.width, at.dy * size.height),
            reach * size.width,
            [
              for (final part in const [1.0, .62, .2, 0.0])
                light.withValues(alpha: strength * part),
            ],
            const [0, .34, .7, 1],
          ),
      );
    }

    pool(tint.end, const Offset(.02, .02), .95, look.paper ? .55 : .52);
    pool(tint.start, const Offset(.96, .12), 1.15, look.paper ? .60 : .62);
    pool(tint.start, const Offset(.1, .42), .7, look.paper ? .22 : .18);
  }

  @override
  bool shouldRepaint(_Ground old) => old.look != look || old.tint != tint;
}
