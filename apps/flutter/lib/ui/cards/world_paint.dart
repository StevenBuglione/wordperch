import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'shell.dart';

double smooth(double t) {
  final c = t.clamp(0.0, 1.0);
  return c * c * (3 - 2 * c);
}

double mixed(double a, double b, double t) => a + (b - a) * t;

Rect putWords(
  Canvas canvas,
  String words,
  Offset at, {
  double size = 13,
  Color color = cardInk,
  bool book = false,
  FontWeight weight = FontWeight.w500,
  double side = -1,
  double width = double.infinity,
  bool lifted = false,
  bool paint = true,
}) {
  final painter = TextPainter(
    text: TextSpan(
      text: words,
      style: type(size, book: book, weight: weight, color: color, height: 1.2)
          .copyWith(
            shadows: lifted
                ? const [Shadow(blurRadius: 7), Shadow(blurRadius: 3)]
                : null,
          ),
    ),
    textAlign: side == 0
        ? TextAlign.center
        : side > 0
        ? TextAlign.right
        : TextAlign.left,
    textDirection: TextDirection.ltr,
  )..layout(maxWidth: width);
  final corner = Offset(
    at.dx - painter.width * (side + 1) / 2,
    at.dy - painter.height / 2,
  );
  if (paint) painter.paint(canvas, corner);
  return corner & painter.size;
}

Paint glowPaint(Color color, double blur, [double width = 0]) => Paint()
  ..color = color
  ..style = width > 0 ? PaintingStyle.stroke : PaintingStyle.fill
  ..strokeWidth = width
  ..strokeCap = StrokeCap.round
  ..maskFilter = MaskFilter.blur(BlurStyle.normal, blur);

Paint linePaint(Color color, double width) => Paint()
  ..color = color
  ..style = PaintingStyle.stroke
  ..strokeWidth = width
  ..strokeCap = StrokeCap.round
  ..strokeJoin = StrokeJoin.round;

double scatter(int n) {
  final v = math.sin(n * 127.1 + 311.7) * 43758.5453;
  return v - v.floorToDouble();
}

class StepRail extends StatelessWidget {
  const StepRail({
    required this.labels,
    required this.index,
    required this.move,
    this.details = const [],
    super.key,
  });
  final List<String> labels, details;
  final int index;
  final ValueChanged<int> move;

  void _pick(double dx, double width) {
    final next = (dx / width * labels.length).floor().clamp(
      0,
      labels.length - 1,
    );
    if (next == index) return;
    Haptics.selection();
    move(next);
  }

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    final last = math.max<int>(0, labels.length - 1);
    final at = math.min<int>(math.max<int>(0, index), last);
    return Semantics(
      slider: true,
      value: labels.elementAtOrNull(at),
      onIncrease: () => move(math.min<int>(at + 1, last)),
      onDecrease: () => move(math.max<int>(at - 1, 0)),
      child: GlassSurface(
        radius: 26,
        overArtwork: true,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(18, 11, 18, 10),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Row(
                spacing: 10,
                children: [
                  Text(
                    labels.elementAtOrNull(at) ?? '',
                    style: type(15, weight: FontWeight.w700, tracking: -.2),
                  ),
                  Expanded(
                    child: Text(
                      details.elementAtOrNull(at) ?? '',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textAlign: TextAlign.right,
                      style: type(13.5, color: cardQuiet),
                    ),
                  ),
                ],
              ),
              LayoutBuilder(
                builder: (context, box) => GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapDown: (d) => _pick(d.localPosition.dx, box.maxWidth),
                  onHorizontalDragUpdate: (d) =>
                      _pick(d.localPosition.dx, box.maxWidth),
                  child: SizedBox(
                    height: 44,
                    child: Row(
                      children: [
                        for (var i = 0; i < labels.length; i++)
                          Expanded(
                            child: Center(
                              child: AnimatedContainer(
                                duration: motion(context, 240),
                                curve: curve,
                                height: i == at ? 26 : 7,
                                width: i == at ? 6 : 7,
                                decoration: BoxDecoration(
                                  borderRadius: BorderRadius.circular(5),
                                  color: i == at
                                      ? Colors.white
                                      : i < at
                                      ? tint.accent
                                      : const Color(0x40ffffff),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
