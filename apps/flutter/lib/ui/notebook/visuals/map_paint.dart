import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/book_map.dart';
import '../../../domain/notebook_visuals/map_layout.dart';
import '../../../domain/notebook_visuals/map_space.dart';
import '../../../domain/notebook_visuals/spring.dart';
import 'look.dart';
import 'springs.dart';

Offset spotOf(Spot spot) => Offset(spot.x, spot.y);

Color orbOf(
  MapThing thing,
  int step, {
  required bool mixed,
  required NotebookLook look,
}) {
  if (mixed && thing.kind != ThingKind.idea) {
    return switch (thing.kind) {
      ThingKind.place => look.secondOrb,
      ThingKind.thing => look.firstOrb,
      _ => NotebookLook.pearl,
    };
  }
  if (step == 0) return NotebookLook.pearl;
  return step.isOdd ? look.secondOrb : look.firstOrb;
}

String initialOf(String name) {
  const articles = {'the', 'a', 'an', 'el', 'la', 'los', 'las', 'un', 'una'};
  final words = name.split(RegExp(r'\s+')).where((word) => word.isNotEmpty);
  final word = words.firstWhere(
    (word) => !articles.contains(word.toLowerCase()),
    orElse: () => words.first,
  );
  final letters = word.characters.where(
    (letter) => RegExp(r'[\p{L}\p{N}]', unicode: true).hasMatch(letter),
  );
  return (letters.firstOrNull ?? word.characters.first).toUpperCase();
}

class ThingPainter extends CustomPainter {
  ThingPainter({
    required this.color,
    required this.radius,
    required this.name,
    required this.initial,
    required this.look,
  });
  final Color color;
  final double radius;
  final TextPainter name, initial;
  final NotebookLook look;

  @override
  void paint(Canvas canvas, Size size) {
    final center = Offset(size.width / 2, radius);
    final wide = radius * 2;
    final box = Rect.fromCircle(center: center, radius: radius);
    canvas
      ..drawCircle(
        center.translate(0, radius * .42),
        radius * .82,
        Paint()
          ..color = Colors.black.withValues(alpha: look.paper ? .22 : .62)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, radius * .34),
      )
      ..drawCircle(
        center,
        radius * .96,
        Paint()
          ..color = color.withValues(alpha: look.paper ? .28 : .52)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, radius * .38),
      )
      ..drawCircle(
        center,
        radius,
        Paint()
          ..shader = ui.Gradient.radial(
            box.topLeft + Offset(wide * .40, wide * .30),
            wide * .85,
            [color, Color.lerp(Colors.black, color, look.paper ? .56 : .32)!],
          ),
      )
      ..drawCircle(
        center,
        radius,
        Paint()
          ..shader = ui.Gradient.radial(
            box.topLeft + Offset(wide * .34, wide * .24),
            wide * .34,
            const [Color(0x78ffffff), Color(0x00ffffff)],
          ),
      );
    initial.paint(
      canvas,
      center - Offset(initial.width / 2, initial.height / 2),
    );
    name.paint(canvas, Offset((size.width - name.width) / 2, wide + 5));
  }

  @override
  bool shouldRepaint(ThingPainter old) =>
      old.name != name ||
      old.color != color ||
      old.look != look ||
      old.radius != radius;
}

const _arrowLength = 8.0;

class TieMotion {
  TieMotion(this.placed, SpringClock clock)
    : line = clock.add(0, pace: 9),
      focus = clock.add(1, pace: 12),
      label = clock.add(0, pace: 13),
      hot = clock.add(0, pace: 10),
      turn = clock.add(1, pace: 12),
      points = [for (final spot in placed.path) spotOf(spot)];
  final PlacedTie placed;
  final Spring line, focus, label, hot, turn;
  final List<Offset> points;
  String words = '', was = '';

  late final Path whole = Path()..addPolygon(points, false);

  late final Path arrow = () {
    if (points.length < 2) return Path();
    final tip = points.last;
    final before = points[math.max(0, points.length - 4)];
    final along = (tip - before).direction;
    Offset back(double turn) =>
        tip - Offset.fromDirection(along + turn, _arrowLength);
    return Path()..addPolygon([back(.55), tip, back(-.55)], false);
  }();

  Path get drawn {
    final grown = line.value.clamp(0.0, 1.0);
    if (grown > .995 || points.length < 4) return whole;
    final last = points.length - 1;
    final reach = last * grown / 2;
    final from = (last / 2 - reach).floor(), to = (last / 2 + reach).ceil();
    return Path()..addPolygon(points.sublist(from, to + 1), false);
  }
}

class TiesPainter extends CustomPainter {
  TiesPainter(this.ties, this.look, this.clock) : super(repaint: clock);
  final List<TieMotion> ties;
  final NotebookLook look;
  final SpringClock clock;

  @override
  void paint(Canvas canvas, Size size) {
    final brush = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    for (final tie in ties) {
      final seen = tie.line.value.clamp(0.0, 1.0);
      if (seen < .01 || tie.points.length < 2) continue;
      final focus = tie.focus.value.clamp(0.0, 1.0);
      brush
        ..strokeWidth = 1.4 + .6 * focus
        ..color = look.second.withValues(
          alpha: seen * ((look.paper ? .30 : .24) + .52 * focus),
        );
      canvas.drawPath(tie.drawn, brush);
      final named = tie.label.value.clamp(0.0, 1.0);
      if (named < .01 || tie.words.isEmpty) continue;
      brush.color = brush.color.withValues(alpha: brush.color.a * named);
      canvas.drawPath(tie.arrow, brush);
    }
  }

  @override
  bool shouldRepaint(TiesPainter old) => old.ties != ties || old.look != look;
}

class WordsKept {
  WordsKept(this.look, this.scaler, this.widest, this.direction);
  final NotebookLook look;
  final TextScaler scaler;
  final double widest;
  final TextDirection direction;
  final _kept = <(String, bool), TextPainter>{};

  TextPainter of(String words, {bool hot = false}) =>
      _kept[(words, hot)] ??= TextPainter(
        text: TextSpan(
          text: words,
          style: look.small.copyWith(
            color: hot ? look.onHot : look.ink,
            height: 1.2,
          ),
        ),
        textScaler: scaler,
        textDirection: direction,
        maxLines: 1,
        ellipsis: '…',
      )..layout(maxWidth: widest - _side * 2);

  static const _side = 9.0;

  Extent box(String words) {
    final painter = of(words);
    return (width: painter.width + _side * 2, height: painter.height + 7);
  }

  bool cut(String words) => of(words).didExceedMaxLines;

  void dispose() {
    for (final painter in _kept.values) {
      painter.dispose();
    }
  }
}

class LabelsPainter extends CustomPainter {
  LabelsPainter({
    required this.ties,
    required this.rings,
    required this.things,
    required this.words,
    required this.look,
    required this.clock,
  }) : super(repaint: clock);
  final List<TieMotion> ties;
  final List<Spring> rings;
  final List<PlacedThing> things;
  final WordsKept words;
  final NotebookLook look;
  final SpringClock clock;

  @override
  void paint(Canvas canvas, Size size) {
    for (final (i, ring) in rings.indexed) {
      final seen = ring.value.clamp(0.0, 1.0);
      if (seen < .01) continue;
      final placed = things[i];
      canvas.drawCircle(
        spotOf(placed.center),
        placed.radius + 4.5 + 7 * (1 - seen),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2
          ..color = look.ink.withValues(alpha: seen),
      );
    }
    for (final tie in ties) {
      final area = tie.placed.label;
      if (area == null || tie.label.value < .01 || tie.words.isEmpty) continue;
      _label(canvas, tie, spotOf(area.center));
    }
  }

  void _label(Canvas canvas, TieMotion tie, Offset center) {
    final seen = tie.label.value.clamp(0.0, 1.0);
    final hot = tie.hot.value.clamp(0.0, 1.0);
    final turn = tie.turn.value.clamp(0.0, 1.0);
    final now = words.box(tie.words);
    final was = tie.was.isEmpty ? now : words.box(tie.was);
    final width = ui.lerpDouble(was.width, now.width, turn)!;
    final box = Rect.fromCenter(
      center: center,
      width: width,
      height: now.height,
    );
    final layered = seen < .995;
    if (layered) {
      canvas
        ..saveLayer(
          box.inflate(3),
          Paint()..color = Colors.white.withValues(alpha: seen),
        )
        ..translate(center.dx, center.dy)
        ..scale(.86 + .14 * seen)
        ..translate(-center.dx, -center.dy);
    }
    final shape = RRect.fromRectAndRadius(box, Radius.circular(box.height / 2));
    canvas
      ..drawRRect(shape, Paint()..color = Color.lerp(look.pill, look.hot, hot)!)
      ..drawRRect(
        shape.deflate(.5),
        Paint()
          ..style = PaintingStyle.stroke
          ..color = look.pillEdge.withValues(
            alpha: look.pillEdge.a * (1 - hot),
          ),
      );
    if (turn < .995 && tie.was.isNotEmpty) {
      _write(canvas, box, center, tie.was, hot > .5, 1 - turn * 1.6);
      _write(canvas, box, center, tie.words, hot > .5, turn * 1.6 - .6);
    } else {
      _write(canvas, box, center, tie.words, false, 1 - hot);
      _write(canvas, box, center, tie.words, true, hot);
    }
    if (layered) canvas.restore();
  }

  void _write(
    Canvas canvas,
    Rect box,
    Offset center,
    String text,
    bool hot,
    double alpha,
  ) {
    if (alpha < .01) return;
    final painter = words.of(text, hot: hot);
    final at = center - Offset(painter.width / 2, painter.height / 2);
    if (alpha > .995) return painter.paint(canvas, at);
    canvas.saveLayer(
      box,
      Paint()..color = Colors.white.withValues(alpha: math.min(1, alpha)),
    );
    painter.paint(canvas, at);
    canvas.restore();
  }

  @override
  bool shouldRepaint(LabelsPainter old) =>
      old.ties != ties || old.words != words || old.look != look;
}
