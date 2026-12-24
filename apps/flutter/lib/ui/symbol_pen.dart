import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui';

import 'package:path_parsing/path_parsing.dart';

enum SymbolWeight {
  regular(.088),
  medium(.107),
  semibold(.126);

  const SymbolWeight(this.stem);
  final double stem;

  double stroke(double box) {
    final points = box * _points / symbolGrid;
    final optical = 1 + (_points - points.clamp(11, 40)) * .012;
    return stem * _points * optical;
  }

  static const _points = 17.0;
}

const symbolGrid = 24.0;

enum SymbolInk { line, solid, flat, cut, gap }

typedef SymbolPart = ({Path path, SymbolInk ink, double weight});

typedef Corner = (double, double, double);

final class SymbolPen {
  final parts = <SymbolPart>[];
  Float64List? _turn;

  void add(Path path, {SymbolInk ink = SymbolInk.line, double weight = 1}) {
    final turn = _turn;
    parts.add((
      path: turn == null ? path : path.transform(turn),
      ink: ink,
      weight: weight,
    ));
  }

  void line(double ax, double ay, double bx, double by, {double weight = 1}) =>
      add(
        Path()
          ..moveTo(ax, ay)
          ..lineTo(bx, by),
        weight: weight,
      );

  void trace(String commands, {SymbolInk ink = SymbolInk.line}) =>
      add(decodeVector([commands]), ink: ink);

  void shape(
    List<Corner> corners, {
    bool open = false,
    SymbolInk ink = SymbolInk.line,
    double weight = 1,
  }) => add(
    roundedShape(corners, open: open),
    ink: ink,
    weight: weight,
  );

  void box(
    double left,
    double top,
    double right,
    double bottom,
    double radius, {
    SymbolInk ink = SymbolInk.line,
  }) => shape([
    (left, top, radius),
    (right, top, radius),
    (right, bottom, radius),
    (left, bottom, radius),
  ], ink: ink);

  void ring(double x, double y, double radius, {double weight = 1}) => add(
    Path()..addOval(Rect.fromCircle(center: Offset(x, y), radius: radius)),
    weight: weight,
  );

  void dot(double x, double y, double radius) => add(
    Path()..addOval(Rect.fromCircle(center: Offset(x, y), radius: radius)),
    ink: SymbolInk.flat,
  );

  void arc(double x, double y, double radius, double from, double sweep) => add(
    Path()..addArc(
      Rect.fromCircle(center: Offset(x, y), radius: radius),
      from * math.pi / 180,
      sweep * math.pi / 180,
    ),
  );

  void slash() {
    parts.add((
      path: decodeVector(['M4.4 3.2L20.8 19.6']),
      ink: SymbolInk.gap,
      weight: 1.5,
    ));
    line(3.6, 3.6, 20.4, 20.4);
  }

  void turned(double degrees, double x, double y, void Function() draw) {
    final angle = degrees * math.pi / 180;
    final cos = math.cos(angle), sin = math.sin(angle);
    final before = _turn;
    _turn = Float64List.fromList([
      ...[cos, sin, 0, 0],
      ...[-sin, cos, 0, 0],
      ...[0, 0, 1, 0],
      ...[x - cos * x + sin * y, y - sin * x - cos * y, 0, 1],
    ]);
    draw();
    _turn = before;
  }
}

List<SymbolPart> joined(List<SymbolPart> parts) {
  final result = <SymbolPart>[];
  for (final part in parts) {
    final last = result.isEmpty ? null : result.last;
    if (last != null && last.ink == part.ink && last.weight == part.weight) {
      last.path.addPath(part.path, Offset.zero);
    } else {
      final path = Path()..addPath(part.path, Offset.zero);
      result.add((path: path, ink: part.ink, weight: part.weight));
    }
  }
  return result;
}

void paintSymbol(
  Canvas canvas,
  Size size,
  Color color,
  List<SymbolPart> parts,
  double stroke,
) {
  final cuts = parts.any(
    (part) => part.ink == SymbolInk.cut || part.ink == SymbolInk.gap,
  );
  final single = parts.length == 1 && parts.first.ink != SymbolInk.solid;
  final layered = cuts || (color.a < 1 && !single);
  final ink = layered ? color.withValues(alpha: 1) : color;
  canvas.save();
  canvas.scale(size.width / symbolGrid, size.height / symbolGrid);
  if (layered) {
    canvas.saveLayer(
      const Rect.fromLTWH(-1, -1, symbolGrid + 2, symbolGrid + 2),
      Paint()..color = Color.from(alpha: color.a, red: 0, green: 0, blue: 0),
    );
  }
  for (final part in parts) {
    final cut = part.ink == SymbolInk.cut || part.ink == SymbolInk.gap;
    final paint = Paint()
      ..color = ink
      ..strokeWidth = stroke * part.weight
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    if (cut) paint.blendMode = BlendMode.clear;
    if (part.ink != SymbolInk.line && part.ink != SymbolInk.gap) {
      canvas.drawPath(part.path, paint);
    }
    if (part.ink != SymbolInk.flat && part.ink != SymbolInk.cut) {
      canvas.drawPath(part.path, paint..style = PaintingStyle.stroke);
    }
  }
  if (layered) canvas.restore();
  canvas.restore();
}

Path roundedShape(List<Corner> corners, {bool open = false}) {
  final path = Path();
  final count = corners.length;
  for (var i = 0; i < count; i++) {
    final (x, y, radius) = corners[i];
    final at = Offset(x, y);
    if (radius <= 0 || (open && (i == 0 || i == count - 1))) {
      i == 0 ? path.moveTo(x, y) : path.lineTo(x, y);
      continue;
    }
    final (bx, by, _) = corners[(i - 1) % count];
    final (cx, cy, _) = corners[(i + 1) % count];
    final back = Offset(bx, by) - at, on = Offset(cx, cy) - at;
    final (reach, pull) = _corner(back, on, radius);
    final enter = at + back / back.distance * reach;
    final leave = at + on / on.distance * reach;
    i == 0 ? path.moveTo(enter.dx, enter.dy) : path.lineTo(enter.dx, enter.dy);
    final a = Offset.lerp(enter, at, pull)!, b = Offset.lerp(leave, at, pull)!;
    path.cubicTo(a.dx, a.dy, b.dx, b.dy, leave.dx, leave.dy);
  }
  if (!open) path.close();
  return path;
}

(double, double) _corner(Offset back, Offset on, double radius) {
  final cos =
      (back.dx * on.dx + back.dy * on.dy) / (back.distance * on.distance);
  final half = math.acos(cos.clamp(-1.0, 1.0)) / 2;
  final arc = math.pi - half * 2;
  final natural = radius / math.tan(half);
  final reach = math.min(
    natural * _ease,
    math.min(back.distance, on.distance) / 2,
  );
  final handle = 4 / 3 * math.tan(arc / 4) * radius / natural;
  return (reach, math.min(1, 1 - (1 - handle) / _ease * .82));
}

const _ease = 1.22;

Path decodeVector(Iterable<String> commands) {
  final builder = _Builder();
  for (final command in commands) {
    writeSvgPathDataToPath(command, builder);
  }
  return builder.path;
}

final class _Builder implements PathProxy {
  final path = Path();
  @override
  void moveTo(double x, double y) => path.moveTo(x, y);
  @override
  void lineTo(double x, double y) => path.lineTo(x, y);
  @override
  void cubicTo(double a, double b, double c, double d, double e, double f) =>
      path.cubicTo(a, b, c, d, e, f);
  @override
  void close() => path.close();
}
