import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'recap.dart';
import 'shell.dart';

const _pen = Color(0xffff7a5c);

Path _through(List<Offset> points) {
  final path = Path();
  if (points.isEmpty) return path;
  path.moveTo(points.first.dx, points.first.dy);
  for (var i = 1; i < points.length; i++) {
    final mid = (points[i - 1] + points[i]) / 2;
    path.quadraticBezierTo(points[i - 1].dx, points[i - 1].dy, mid.dx, mid.dy);
  }
  return path..lineTo(points.last.dx, points.last.dy);
}

class InkPage extends StatefulWidget {
  const InkPage({
    required this.text,
    required this.said,
    required this.circle,
    super.key,
  });
  final String text, said;
  final ValueChanged<String> circle;
  @override
  State<InkPage> createState() => _InkPageState();
}

class _InkPageState extends State<InkPage> with SingleTickerProviderStateMixin {
  late final settle = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 520),
  );
  List<Offset> ink = [];
  List<TextRange> found = [];
  late TextPainter words;
  final style = type(
    23,
    book: true,
    color: const Color(0xff2b1c16),
    height: 1.62,
    optical: true,
  );

  @override
  void dispose() {
    settle.dispose();
    super.dispose();
  }

  void finish() {
    if (ink.length < 6) return setState(() => ink = []);
    final loop = _through(ink)..close();
    final hits = <TextRange>[];
    for (final word in RegExp(r'\S+').allMatches(widget.text)) {
      final boxes = words.getBoxesForSelection(
        TextSelection(baseOffset: word.start, extentOffset: word.end),
      );
      if (boxes.any((b) => loop.contains(b.toRect().center))) {
        hits.add(TextRange(start: word.start, end: word.end));
      }
    }
    if (hits.isEmpty) return setState(() => ink = []);
    Haptics.commit();
    setState(
      () => found = [TextRange(start: hits.first.start, end: hits.last.end)],
    );
    settle.forward(from: 0);
    widget.circle(widget.text.substring(hits.first.start, hits.last.end));
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return ColoredBox(
      color: const Color(0xffefe2cd),
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned(
            left: 30,
            right: 30,
            top: safe.top + 70,
            bottom: safe.bottom + 170,
            child: LayoutBuilder(
              builder: (context, box) {
                words = TextPainter(
                  text: TextSpan(text: widget.text, style: style),
                  textDirection: TextDirection.ltr,
                )..layout(maxWidth: box.maxWidth);
                return Semantics(
                  label: widget.text,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onPanStart: (d) => setState(() {
                      settle.value = 0;
                      found = [];
                      ink = [d.localPosition];
                    }),
                    onPanUpdate: (d) =>
                        setState(() => ink = [...ink, d.localPosition]),
                    onPanEnd: (_) => finish(),
                    child: AnimatedBuilder(
                      animation: settle,
                      builder: (context, _) => CustomPaint(
                        size: box.biggest,
                        painter: _InkPainter(words, ink, found, settle.value),
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
          Positioned(
            left: 14,
            right: 14,
            bottom: safe.bottom + 12,
            child: AnimatedSwitcher(
              duration: motion(context, 360),
              child: found.isEmpty
                  ? Padding(
                      key: const ValueKey('hint'),
                      padding: const EdgeInsets.all(20),
                      child: Text(
                        'Circle any words with your finger or a pencil',
                        textAlign: TextAlign.center,
                        style: type(
                          17,
                          color: const Color(0xff6b5142),
                          height: 1.4,
                        ),
                      ),
                    )
                  : DecoratedBox(
                      key: ValueKey(widget.said),
                      decoration: BoxDecoration(
                        color: const Color(0xff1f1714),
                        borderRadius: BorderRadius.circular(30),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(22, 20, 22, 22),
                        child: Reveal(
                          widget.said,
                          style: type(17.5, height: 1.42),
                        ),
                      ),
                    ),
            ),
          ),
        ],
      ),
    );
  }
}

class _InkPainter extends CustomPainter {
  _InkPainter(this.words, this.ink, this.found, this.t);
  final TextPainter words;
  final List<Offset> ink;
  final List<TextRange> found;
  final double t;
  @override
  void paint(Canvas canvas, Size size) {
    for (final range in found) {
      for (final box in words.getBoxesForSelection(
        TextSelection(baseOffset: range.start, extentOffset: range.end),
      )) {
        final r = box.toRect().inflate(2);
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(r.left, r.top + 6, r.width * t, r.height - 10),
            const Radius.circular(7),
          ),
          Paint()..color = const Color(0x8cffb84d),
        );
      }
    }
    words.paint(canvas, Offset.zero);
    canvas.drawPath(
      _through(ink),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 4
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..color = _pen.withValues(alpha: 1 - t),
    );
  }

  @override
  bool shouldRepaint(_InkPainter old) => true;
}

class _Shape {
  _Shape(this.raw, this.center, this.radius, this.name, this.from, this.to);
  final List<Offset> raw;
  final Offset center;
  final double radius;
  final String name;
  final int from, to;
  double t = 0;
}

class SketchPad extends StatefulWidget {
  const SketchPad({required this.names, super.key});
  final List<String> names;
  @override
  State<SketchPad> createState() => _SketchPadState();
}

class _SketchPadState extends State<SketchPad>
    with SingleTickerProviderStateMixin {
  late final tidy = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 700),
  );
  final shapes = <_Shape>[];
  List<Offset> ink = [];

  List<_Shape> get circles => [
    for (final s in shapes)
      if (s.radius > 0) s,
  ];

  @override
  void dispose() {
    tidy.dispose();
    super.dispose();
  }

  void finish() {
    final raw = ink;
    ink = [];
    if (raw.length < 5) return setState(() {});
    var long = 0.0;
    var box = Rect.fromPoints(raw.first, raw.first);
    for (var i = 1; i < raw.length; i++) {
      long += (raw[i] - raw[i - 1]).distance;
      box = box.expandToInclude(Rect.fromPoints(raw[i], raw[i]));
    }
    final closed = (raw.first - raw.last).distance < long * .24 && long > 90;
    if (closed) {
      shapes.add(
        _Shape(
          raw,
          box.center,
          math.max(34, (box.width + box.height) / 4),
          widget.names[circles.length % widget.names.length],
          -1,
          -1,
        ),
      );
    } else {
      final nodes = circles;
      int near(Offset at) {
        var best = -1;
        var gap = 110.0;
        for (final (i, n) in nodes.indexed) {
          final away = (n.center - at).distance - n.radius;
          if (away < gap) {
            gap = away;
            best = i;
          }
        }
        return best;
      }

      final from = near(raw.first), to = near(raw.last);
      if (from < 0 || to < 0 || from == to) return setState(() {});
      shapes.add(_Shape(raw, box.center, 0, '', from, to));
    }
    Haptics.commit();
    setState(() {});
    tidy.forward(from: 0);
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return ColoredBox(
      color: const Color(0xff15131a),
      child: Stack(
        fit: StackFit.expand,
        children: [
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onPanStart: (d) => setState(() {
              for (final s in shapes) {
                s.t = 1;
              }
              ink = [d.localPosition];
            }),
            onPanUpdate: (d) => setState(() => ink = [...ink, d.localPosition]),
            onPanEnd: (_) => finish(),
            child: AnimatedBuilder(
              animation: tidy,
              builder: (context, _) => CustomPaint(
                painter: _SketchPainter(shapes, circles, ink, tidy.value),
              ),
            ),
          ),
          Positioned(
            left: 26,
            right: 26,
            top: safe.top + 64,
            child: IgnorePointer(
              child: Text(
                shapes.isEmpty
                    ? 'Draw a rough circle for a person'
                    : circles.length < 2
                    ? 'Now draw another'
                    : shapes.length == circles.length
                    ? 'Join two of them with a line'
                    : 'Keep going. It tidies as you draw.',
                style: type(
                  28,
                  weight: FontWeight.w700,
                  tracking: -.7,
                  height: 1.14,
                ),
              ),
            ),
          ),
          if (shapes.isNotEmpty)
            Positioned(
              right: 18,
              bottom: safe.bottom + 14,
              child: GestureDetector(
                onTap: () => setState(shapes.clear),
                child: GlassSurface(
                  overArtwork: true,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 20,
                      vertical: 14,
                    ),
                    child: Text(
                      'Start again',
                      style: type(16, weight: FontWeight.w600),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _SketchPainter extends CustomPainter {
  _SketchPainter(this.shapes, this.nodes, this.ink, this.now);
  final List<_Shape> shapes, nodes;
  final List<Offset> ink;
  final double now;

  @override
  void paint(Canvas canvas, Size size) {
    for (var x = 24.0; x < size.width; x += 26) {
      for (var y = 24.0; y < size.height; y += 26) {
        canvas.drawCircle(
          Offset(x, y),
          1,
          Paint()..color = const Color(0x1fffffff),
        );
      }
    }
    for (final (i, s) in shapes.indexed) {
      if (s.radius > 0) continue;
      final t = _at(i);
      final a = nodes[s.from], b = nodes[s.to];
      final way = (b.center - a.center).direction;
      final from = a.center + Offset.fromDirection(way, a.radius);
      final to = b.center - Offset.fromDirection(way, b.radius);
      canvas.drawPath(
        _through([
          for (final (n, p) in s.raw.indexed)
            Offset.lerp(p, Offset.lerp(from, to, n / (s.raw.length - 1)), t)!,
        ]),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 4 - t
          ..strokeCap = StrokeCap.round
          ..color = Color.lerp(Colors.white, _pen, t)!,
      );
    }
    for (final (i, s) in shapes.indexed) {
      if (s.radius == 0) continue;
      final t = _at(i);
      final color = hueFor(s.name);
      canvas.drawCircle(
        s.center,
        s.radius * t,
        Paint()..color = color.withValues(alpha: t),
      );
      canvas.drawPath(
        _through([
          for (final p in s.raw)
            Offset.lerp(
              p,
              s.center +
                  Offset.fromDirection((p - s.center).direction, s.radius),
              t,
            )!,
        ]),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 4 - t * 1.6
          ..strokeCap = StrokeCap.round
          ..color = Colors.white.withValues(alpha: 1 - t * .4),
      );
      if (t > .4) {
        final word = TextPainter(
          text: TextSpan(
            text: s.name,
            style: type(
              17,
              weight: FontWeight.w600,
              color: Colors.white.withValues(alpha: (t - .4) / .6),
            ),
          ),
          textDirection: TextDirection.ltr,
        )..layout();
        word.paint(canvas, s.center - Offset(word.width / 2, word.height / 2));
      }
    }
    canvas.drawPath(
      _through(ink),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 4
        ..strokeCap = StrokeCap.round
        ..color = Colors.white,
    );
  }

  double _at(int i) => i == shapes.length - 1 && shapes[i].t < 1
      ? Curves.easeInOutCubic.transform(now)
      : 1;

  @override
  bool shouldRepaint(_SketchPainter old) => true;
}
