import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../scene/figure.dart';
import '../scene/scene_painter.dart';
import '../scene/spec.dart';
import '../scene/things.dart';
import 'models.dart';
import 'world_paint.dart';

typedef _Sprite = (double y, void Function() draw);

class FloorPlan extends CustomPainter {
  FloorPlan({
    required this.rooms,
    required this.doors,
    required this.people,
    required this.beats,
    required this.from,
    required this.to,
    required this.t,
    required this.turn,
  });
  final List<Fields> rooms, doors, people, beats;
  final int from, to;
  final double t, turn;

  static const tall = 80.0;
  static const _tints = ['plum', 'brown', 'navy', 'olive', 'teal', 'grey'];

  @override
  bool shouldRepaint(FloorPlan old) => true;

  late Size _size;

  Rect area(Fields r) => Rect.fromLTWH(
    r.number('x') / 100 * _size.width,
    r.number('y') / 100 * _size.height,
    r.number('w', 40) / 100 * _size.width,
    r.number('h', 40) / 100 * _size.height,
  ).deflate(2);

  double wall(Rect r) => math.min(48, r.height * .34);

  Rect ground(Rect r) => Rect.fromLTRB(
    r.left + 10,
    r.top + wall(r) + 6,
    r.right - 10,
    r.bottom - 16,
  );

  Fields? room(String id) =>
      rooms.where((r) => r.text('id') == id).firstOrNull ?? rooms.firstOrNull;

  Offset within(Fields r, double x, double y) {
    final g = ground(area(r));
    return Offset(
      g.left + g.width * x.clamp(0, 100) / 100,
      g.top + g.height * y.clamp(0, 100) / 100,
    );
  }

  Map<String, (Offset, Fields)> cast(int beat) {
    final who = beats[beat].rows('who');
    final out = <String, (Offset, Fields)>{};
    for (final w in who) {
      final r = room(w.text('room'));
      if (r == null) continue;
      final here = who.where((o) => o.text('room') == w.text('room')).toList();
      final i = here.indexOf(w), n = here.length;
      out[w.text('id')] = (
        within(
          r,
          w.number('x', 100 * (i + 1) / (n + 1)),
          w.number('y', n > 2 && i.isOdd ? 84 : 58),
        ),
        w,
      );
    }
    return out;
  }

  List<Offset> gate(Fields a, Fields b) {
    final p = area(a), q = area(b);
    final top = math.max(p.top, q.top), low = math.min(p.bottom, q.bottom);
    final left = math.max(p.left, q.left), right = math.min(p.right, q.right);
    if (low - top > 40 && right - left < 8 && right - left > -12) {
      final y = math.min(low - 16, (top + low) / 2 + 30);
      return [Offset((left + right) / 2, y)];
    }
    if (right - left > 40 && low - top < 8 && low - top > -12) {
      return [Offset((left + right) / 2, (low + top) / 2)];
    }
    final m = ground(p), n = ground(q);
    final x = right - left > 40 ? left + (right - left) * .66 : null;
    return [
      Offset(x ?? m.center.dx, m.bottom + 8),
      Offset(x ?? n.center.dx, n.top + 8),
    ];
  }

  List<Offset> route(String a, String b) {
    if (a == b) return const [];
    final seen = {a: const <String>[]};
    final queue = [a];
    while (queue.isNotEmpty) {
      final at = queue.removeAt(0);
      if (at == b) break;
      for (final d in doors) {
        final ends = [d.text('from'), d.text('to')];
        if (!ends.contains(at)) continue;
        final next = ends.first == at ? ends.last : ends.first;
        if (seen.containsKey(next)) continue;
        seen[next] = [...seen[at]!, next];
        queue.add(next);
      }
    }
    var at = a;
    final out = <Offset>[];
    for (final next in seen[b] ?? [b]) {
      out.addAll(gate(room(at)!, room(next)!));
      at = next;
    }
    return out;
  }

  (Offset, double) along(List<Offset> points, double t) {
    var total = 0.0;
    for (var i = 1; i < points.length; i++) {
      total += (points[i] - points[i - 1]).distance;
    }
    var left = total * t;
    for (var i = 1; i < points.length; i++) {
      final step = points[i] - points[i - 1];
      if (left <= step.distance && step.distance > 0) {
        return (points[i - 1] + step * (left / step.distance), step.dx);
      }
      left -= step.distance;
    }
    return (points.last, 0);
  }

  double lit(String id) {
    double at(int n) {
      final named = beats[n].text('room');
      if (named.isNotEmpty) return named == id ? 1 : 0;
      return beats[n].rows('who').any((w) => w.text('room') == id) ? 1 : 0;
    }

    return mixed(at(from), at(to), t);
  }

  double present(Fields f) {
    double at(int n) =>
        n >= f.whole('enters') && n < f.whole('leaves', 999) ? 1 : 0;
    return mixed(at(from), at(to), t);
  }

  @override
  void paint(Canvas canvas, Size size) {
    _size = size;
    for (final (i, r) in rooms.indexed) {
      _room(canvas, r, i);
    }
    for (final d in doors) {
      final a = room(d.text('from')), b = room(d.text('to'));
      if (a != null && b != null) _door(canvas, gate(a, b));
    }
    final sprites = <_Sprite>[
      for (final r in rooms)
        for (final f in r.rows('things')) _thing(canvas, r, f),
      ..._people(canvas),
    ]..sort((a, b) => a.$1.compareTo(b.$1));
    for (final s in sprites) {
      s.$2();
    }
    for (final r in rooms) {
      putWords(
        canvas,
        r.text('name'),
        area(r).topLeft + const Offset(12, 14),
        size: 12.5,
        weight: FontWeight.w600,
        lifted: true,
        color: Color.lerp(
          const Color(0xffa9a3a6),
          Colors.white,
          lit(r.text('id')),
        )!,
      );
    }
  }

  void _room(Canvas canvas, Fields r, int i) {
    final box = area(r), on = lit(r.text('id'));
    final tint = colorNamed(r.text('tint', _tints[i % _tints.length]))!;
    final back = Color.lerp(
      const Color(0xff17141a),
      Color.lerp(tint, const Color(0xff6d5a52), .35),
      .3 + .4 * on,
    )!;
    final boards = Color.lerp(
      const Color(0xff141116),
      Color.lerp(const Color(0xff8a6243), tint, .3),
      .28 + .44 * on,
    )!;
    final shell = RRect.fromRectAndRadius(box, const Radius.circular(10));
    if (on > 0) {
      canvas.drawRRect(shell, glowPaint(tint.withValues(alpha: .5 * on), 22));
    }
    canvas
      ..save()
      ..clipRRect(shell)
      ..drawRect(box, Paint()..color = boards);
    final top = box.top + wall(box);
    var gap = 9.0;
    for (var y = top + gap; y < box.bottom; y += gap) {
      gap += 1.4;
      canvas.drawLine(
        Offset(box.left, y),
        Offset(box.right, y),
        linePaint(const Color(0x24000000), 1.2),
      );
    }
    canvas
      ..drawRect(
        Rect.fromLTRB(box.left, box.top, box.right, top),
        Paint()..color = back,
      )
      ..drawRect(
        Rect.fromLTRB(box.left, top - 4, box.right, top),
        Paint()..color = const Color(0x4d000000),
      );
    final lamp = Offset(box.center.dx, top + (box.bottom - top) * .4);
    canvas
      ..drawCircle(
        lamp,
        box.longestSide * .4,
        glowPaint(
          const Color(0xffffc47a).withValues(alpha: .2 * on),
          box.shortestSide * .22,
        ),
      )
      ..restore()
      ..drawRRect(
        shell,
        linePaint(Color.fromRGBO(255, 244, 230, .12 + .2 * on), 1.4),
      );
  }

  void _door(Canvas canvas, List<Offset> gate) {
    if (gate.length == 1) {
      canvas
        ..drawOval(
          Rect.fromCenter(center: gate.first, width: 34, height: 22),
          glowPaint(const Color(0x66ffd9a0), 7),
        )
        ..drawOval(
          Rect.fromCenter(center: gate.first, width: 26, height: 13),
          Paint()..color = const Color(0xffd9b482),
        );
      return;
    }
    final path = Path()
      ..moveTo(gate.first.dx, gate.first.dy)
      ..lineTo(gate.last.dx, gate.last.dy);
    for (final m in path.computeMetrics()) {
      for (var d = 0.0; d < m.length; d += 9) {
        canvas.drawPath(
          m.extractPath(d, d + 4),
          linePaint(const Color(0x88ffe6c0), 2.4),
        );
      }
    }
  }

  Look? look(Fields f) {
    final parts = [
      for (final p in f.rows('parts').take(24)) (p.text('tone'), p.text('d')),
    ];
    if (parts.isEmpty) return looks[f.text('kind')];
    return Look(
      (f.number('tall', 60) / 100).clamp(.04, 2.6),
      0xff8a7a6c,
      parts,
      hangs: f.flag('hangs') ? 1 : 0,
    );
  }

  _Sprite _thing(Canvas canvas, Fields r, Fields f) {
    final look = this.look(f);
    final box = area(r);
    final hangs = (look?.hangs ?? 0) > 0;
    final spot =
        within(r, f.number('x', 50), f.number('y', 40)) -
        Offset(0, f.number('up') / 100 * tall);
    final at = hangs ? Offset(spot.dx, box.top + wall(box) - 7) : spot;
    return (
      hangs ? box.top : at.dy + f.number('up') / 100 * tall + .1,
      () {
        final shown = present(f);
        if (look == null || shown <= 0) return;
        final high = hangs
            ? wall(box) * .72
            : math.min(
                tall * .86 * look.tall * f.number('size', 1).clamp(.4, 2),
                at.dy - box.top - 6,
              );
        _sprite(canvas, at, high / 100, shown, f.text('facing') == 'left', () {
          paintParts(
            canvas,
            look.parts,
            colorNamed(f.text('color')) ?? Color(look.color),
            null,
          );
        }, flat: hangs);
        if (look.glow > 0) {
          canvas.drawCircle(
            at - Offset(0, high * .7),
            30 * look.glow,
            Paint()
              ..blendMode = BlendMode.plus
              ..color = Color.fromRGBO(
                255,
                170,
                80,
                (.17 + .03 * math.sin(turn * math.pi * 40)) * shown,
              )
              ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 14),
          );
        }
      },
    );
  }

  Iterable<_Sprite> _people(Canvas canvas) sync* {
    final was = cast(from), will = cast(to);
    for (final (i, p) in people.indexed) {
      final t = (this.t * 1.4 - .4 * i / people.length).clamp(0.0, 1.0);
      final id = p.text('id');
      final a = was[id], b = will[id];
      if (a == null && b == null) continue;
      final start = a ?? b!, end = b ?? a!;
      final way = [
        start.$1,
        ...route(start.$2.text('room'), end.$2.text('room')),
        end.$1,
      ];
      final (at, going) = along(way, t);
      final moving = t > 0 && t < .97 && (end.$1 - start.$1).distance > 14;
      final last = t < .5 ? start.$2 : end.$2;
      final shown = mixed(a == null ? 0 : 1, b == null ? 0 : 1, t);
      final left = moving && going != 0
          ? going < 0
          : last.text('facing') == 'left';
      final high = tall * p.number('size', 1).clamp(.5, 1.6);
      if (p.text('name').isNotEmpty) {
        yield (
          double.infinity,
          () => putWords(
            canvas,
            p.text('name'),
            at + const Offset(0, 9),
            size: 12.5,
            side: 0,
            weight: FontWeight.w600,
            lifted: true,
            color: Colors.white.withValues(alpha: shown),
          ),
        );
      }
      yield (
        at.dy,
        () {
          final look = this.look(p);
          _sprite(canvas, at, high * (look?.tall ?? 1) / 100, shown, left, () {
            if (look != null) {
              paintParts(
                canvas,
                look.parts,
                colorNamed(p.text('color')) ?? Color(look.color),
                null,
              );
              return;
            }
            FigurePen(
              canvas,
              Figure({
                ...p,
                'pose': moving ? 'walk' : last.text('pose', 'stand'),
              }, 50),
              turn * (moving ? 6 : 1),
            ).draw();
          });
        },
      );
    }
  }

  void _sprite(
    Canvas canvas,
    Offset at,
    double scale,
    double shown,
    bool left,
    VoidCallback draw, {
    bool flat = false,
  }) {
    if (!flat) {
      canvas.drawOval(
        Rect.fromCenter(center: at, width: 46 * scale, height: 11 * scale),
        glowPaint(Colors.black.withValues(alpha: .5 * shown), 3),
      );
    }
    canvas
      ..saveLayer(
        Rect.fromCenter(center: at, width: 420 * scale, height: 420 * scale),
        Paint()..color = Colors.white.withValues(alpha: shown),
      )
      ..translate(at.dx, at.dy)
      ..scale(left ? -scale : scale, scale);
    draw();
    canvas.restore();
  }
}
