import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/growth.dart';
import 'look.dart';

class PointField extends ChangeNotifier {
  int level = 0;
  double points = 2, kept = 1, veil = 0;
  double pull = 1;
  bool outward = true;

  void set(double count, {bool still = false}) {
    final next = tally(count);
    if (next.level != level && !still) {
      outward = next.level > level;
      pull = 0;
    }
    if (still) pull = 1;
    level = next.level;
    points = next.points;
  }

  void dress(double kept, double veil) {
    this.kept = kept;
    this.veil = veil;
    notifyListeners();
  }

  bool advance(double seconds) {
    if (pull < 1) pull = math.min(1, pull + seconds / .75);
    notifyListeners();
    return pull < 1;
  }
}

class CountPainter extends CustomPainter {
  CountPainter(this.field, this.look) : super(repaint: field);
  final PointField field;
  final StageLook look;
  static final _turn = math.pi * (3 - math.sqrt(5));

  @override
  void paint(Canvas canvas, Size size) {
    final reach = math.min(size.width * .44, size.height * .43);
    final middle = Offset(size.width / 2, size.height * .47);
    final pull = StageLook.settle.transform(field.pull);
    if (field.pull < 1) {
      final (many, scale) = field.outward
          ? (1000.0, 1 - pull * .985)
          : (1.0, 1 + pull * 24);
      _draw(canvas, middle, reach, many, scale, 1 - pull);
    }
    final from = field.outward ? 1.0 + 2.2 * (1 - pull) : pull;
    _draw(
      canvas,
      middle,
      reach,
      math.max(1, field.points),
      from,
      field.pull >= 1 ? 1 : pull,
    );
  }

  void _draw(
    Canvas canvas,
    Offset middle,
    double reach,
    double many,
    double scale,
    double alpha,
  ) {
    if (alpha <= .01 || scale <= 0) return;
    final whole = many.floor();
    final gap = math.min(52, reach / math.sqrt(math.max(1, many)));
    final wide = (gap * .5).clamp(2.6, 15.0) * math.min(1.6, scale);
    final kept = field.kept >= 1
        ? whole + 1
        : math.max(0, (field.kept * many).round());
    final bright = Float32List((math.min(kept, whole) + 1) * 2);
    final gone = Float32List(math.max(0, whole - kept) * 2);
    var b = 0, g = 0;
    Offset place(int i) {
      final far = gap * math.sqrt(i + .5) * scale;
      return middle + Offset.fromDirection(i * _turn, far);
    }

    for (var i = 0; i < whole; i++) {
      final at = place(i);
      if (i < kept) {
        bright[b++] = at.dx;
        bright[b++] = at.dy;
      } else {
        gone[g++] = at.dx;
        gone[g++] = at.dy;
      }
    }
    final paint = Paint()
      ..strokeCap = StrokeCap.round
      ..strokeWidth = wide;
    final shade = alpha * (1 - field.veil * .82);
    if (g > 0) {
      canvas.drawRawPoints(
        ui.PointMode.points,
        Float32List.sublistView(gone, 0, g),
        paint..color = look.ink.withValues(alpha: .13 * shade),
      );
    }
    if (b > 0) {
      canvas.drawRawPoints(
        ui.PointMode.points,
        Float32List.sublistView(bright, 0, b),
        paint
          ..color = Color.lerp(
            look.first,
            look.ink,
            .25,
          )!.withValues(alpha: shade),
      );
    }
    final part = many - whole;
    if (part > .02 && whole < kept) {
      canvas.drawCircle(
        place(whole),
        wide / 2 * part,
        Paint()..color = look.first.withValues(alpha: shade * part),
      );
    }
  }

  @override
  bool shouldRepaint(CountPainter old) =>
      old.field != field || old.look != look;
}
