import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import '../../ui/glass_look.dart';
import '../../ui/glass_pane.dart';

class RingGlassPane extends StatelessWidget {
  const RingGlassPane({
    required this.shapes,
    required this.look,
    required this.child,
    this.rings = 5,
    super.key,
  });

  final List<GlassShape> Function(Size size) shapes;
  final GlassLook look;
  final Widget child;
  final int rings;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => Stack(
      children: [
        for (final shape in shapes(box.biggest)) ...[
          Positioned.fill(
            child: ClipPath(
              clipper: _Ring(shape, 0, null),
              child: BackdropFilter(
                filter: look.frost(),
                child: const SizedBox.expand(),
              ),
            ),
          ),
          for (var ring = 0; ring < rings; ring++) _ring(context, shape, ring),
        ],
        child,
      ],
    ),
  );

  Widget _ring(BuildContext context, GlassShape shape, int ring) {
    final band = math.min(GlassLook.band, shape.box.shortestSide / 2 * .62);
    final outer = band * ring / rings;
    final inner = band * (ring + 1) / rings;
    final near = 1 - (outer + inner) / 2 / band;
    final shift =
        look.bend *
        math.min(shape.box.shortestSide / 48, 1) *
        math.pow(near, 2.2);
    final ratio = MediaQuery.devicePixelRatioOf(context);
    final center = shape.box.center * ratio;
    final wide = shape.box.width / 2, tall = shape.box.height / 2;
    final x = wide / math.max(wide - shift, 1);
    final y = tall / math.max(tall - shift, 1);
    final matrix = Matrix4.identity()
      ..translateByDouble(center.dx, center.dy, 0, 1)
      ..scaleByDouble(x, y, 1, 1)
      ..translateByDouble(-center.dx, -center.dy, 0, 1);
    return Positioned.fill(
      child: ClipPath(
        clipper: _Ring(shape, outer, inner),
        child: BackdropFilter(
          filter: ui.ImageFilter.compose(
            outer: look.frost(),
            inner: ui.ImageFilter.matrix(matrix.storage),
          ),
          child: const SizedBox.expand(),
        ),
      ),
    );
  }
}

class _Ring extends CustomClipper<Path> {
  const _Ring(this.shape, this.outer, this.inner);
  final GlassShape shape;
  final double outer;
  final double? inner;

  @override
  Path getClip(Size size) {
    final path = Path()
      ..fillType = PathFillType.evenOdd
      ..addRSuperellipse(shape.outline(Offset.zero, by: outer));
    if (inner case final inner?) {
      path.addRSuperellipse(shape.outline(Offset.zero, by: inner));
    }
    return path;
  }

  @override
  bool shouldReclip(_Ring old) => true;
}
