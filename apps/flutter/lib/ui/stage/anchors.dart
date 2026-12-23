import 'package:material_ui/material_ui.dart';

typedef StageAnchor = ({Rect box, String text, TextStyle style, double wide});

class StageAnchors {
  final _held = <String, StageAnchor>{};
  void put(String thing, StageAnchor anchor) => _held[thing] = anchor;
  StageAnchor? operator [](String thing) => _held[thing];
}

class Carrier extends StatelessWidget {
  const Carrier({
    required this.thing,
    required this.from,
    required this.to,
    required this.progress,
    required this.scaler,
    super.key,
  });
  final String thing;
  final StageAnchor from;
  final StageAnchors to;
  final Animation<double> progress;
  final TextScaler scaler;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: ExcludeSemantics(
      child: RepaintBoundary(
        child: CustomPaint(
          painter: _CarryPainter(thing, from, to, progress, scaler),
          size: Size.infinite,
        ),
      ),
    ),
  );
}

class _CarryPainter extends CustomPainter {
  _CarryPainter(this.thing, this.from, this.to, this.progress, this.scaler)
    : super(repaint: progress);
  final String thing;
  final StageAnchor from;
  final StageAnchors to;
  final Animation<double> progress;
  final TextScaler scaler;

  @override
  void paint(Canvas canvas, Size size) {
    final target = to[thing] ?? from;
    final t = progress.value;
    final box = Rect.lerp(from.box, target.box, t)!;
    void draw(StageAnchor side, double alpha) {
      if (alpha <= .01 || side.box.width <= 0) return;
      final painter = TextPainter(
        text: TextSpan(text: side.text, style: side.style),
        textDirection: TextDirection.ltr,
        textScaler: scaler,
      )..layout(maxWidth: side.wide);
      final scale = box.width / side.box.width;
      canvas
        ..saveLayer(
          box.inflate(24),
          Paint()..color = Colors.white.withValues(alpha: alpha),
        )
        ..translate(box.left, box.top)
        ..scale(scale);
      painter.paint(canvas, Offset.zero);
      canvas.restore();
      painter.dispose();
    }

    draw(from, 1 - ((t - .35) / .4).clamp(0.0, 1.0));
    draw(target, ((t - .25) / .4).clamp(0.0, 1.0));
  }

  @override
  bool shouldRepaint(_CarryPainter old) => true;
}
