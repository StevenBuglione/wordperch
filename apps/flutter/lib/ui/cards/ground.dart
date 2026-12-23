import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class Ground {
  Ground(this.size, this.stops, this.terrain, String kind)
    : base = _read(kind) {
    final globe = stops.any((s) => s['lat'] is num);
    if (globe) {
      final lats = [for (final s in stops) s.number('lat')];
      final lons = [for (final s in stops) s.number('lon')];
      final north = lats.reduce(math.max), south = lats.reduce(math.min);
      final west = lons.reduce(math.min), east = lons.reduce(math.max);
      final squash = math.cos((north + south) / 2 * math.pi / 180);
      const pad = 54.0;
      final scale = math.min(
        (size.width - pad * 2) / math.max((east - west) * squash, 1e-4),
        (size.height - pad * 2) / math.max(north - south, 1e-4),
      );
      place = (a, b) => Offset(
        size.width / 2 + (b - (west + east) / 2) * squash * scale,
        size.height / 2 - (a - (north + south) / 2) * scale,
      );
    } else {
      place = (a, b) => Offset(a / 100 * size.width, b / 100 * size.height);
    }
    spots = [
      for (final s in stops)
        globe
            ? place(s.number('lat'), s.number('lon'))
            : place(s.number('x'), s.number('y')),
    ];
    route = _through(spots, false);
    metric = route.computeMetrics().firstOrNull;
    legs = [0];
    if (metric != null) {
      for (final spot in spots.skip(1).take(math.max(0, spots.length - 2))) {
        legs.add(_nearest(spot, legs.last));
      }
      legs.add(metric!.length);
    }
    badges = _apart();
    picture = _draw();
    names = _named();
  }

  final Size size;
  final List<Fields> stops, terrain;
  final GroundKind base;
  late final Offset Function(double, double) place;
  late final List<Offset> spots;
  late final Path route;
  late final ui.PathMetric? metric;
  late final List<double> legs;
  late final ui.Picture picture;
  late final List<Offset> badges;
  late final List<(String, Offset)> names;
  final water = <Path>[];

  List<Offset> _apart() {
    final all = [...spots];
    for (var round = 0; round < 60; round++) {
      for (var a = 0; a < all.length; a++) {
        for (var b = a + 1; b < all.length; b++) {
          var gap = all[b] - all[a];
          if (gap.distance >= 58) continue;
          if (gap.distance < .1) gap = const Offset(1, .4);
          final push = gap / gap.distance * (58 - gap.distance) / 2;
          all[a] -= push;
          all[b] += push;
        }
      }
      for (var k = 0; k < all.length; k++) {
        all[k] = Offset(
          all[k].dx.clamp(34, math.max(34, size.width - 34)),
          all[k].dy.clamp(34, math.max(34, size.height - 34)),
        );
      }
    }
    return all;
  }

  List<(String, Offset)> _named() {
    final trail = <Offset>[
      if (metric != null)
        for (var d = 0.0; d < metric!.length; d += 8)
          metric!.getTangentForOffset(d)!.position,
    ];
    return [
      for (final t in terrain.take(16))
        if (t.text('name').isNotEmpty)
          if ([..._points(t['area']), ..._points(t['line'])] case final all
              when all.isNotEmpty)
            (
              t.text('name'),
              _clear(
                t.text('name').length * 4.0 + 6,
                _points([t['label']]).firstOrNull ??
                    all.reduce((a, b) => a + b) / all.length.toDouble(),
                trail,
              ),
            ),
    ];
  }

  Offset _clear(double half, Offset home, List<Offset> trail) {
    var best = home, least = double.infinity;
    for (var ring = 0; ring < 5; ring++) {
      for (var k = 0; k < (ring == 0 ? 1 : 8); k++) {
        final a = k * math.pi / 4;
        final wish = home + Offset(math.cos(a), math.sin(a)) * (ring * 18.0);
        final spot = Offset(
          wish.dx.clamp(half + 8, math.max(half + 8, size.width - half - 8)),
          wish.dy.clamp(42, math.max(42, size.height - 42)),
        );
        final box = Rect.fromCenter(center: spot, width: half * 2, height: 20);
        final cost =
            ring.toDouble() +
            badges.where(box.inflate(26).contains).length * 40 +
            trail.where(box.inflate(4).contains).length * 6;
        if (cost < least) {
          least = cost;
          best = spot;
        }
      }
    }
    return best;
  }

  static GroundKind _read(String name) =>
      GroundKind.values.where((k) => k.name == name).firstOrNull ??
      GroundKind.land;

  double _nearest(Offset spot, double from) {
    var best = from, near = double.infinity;
    for (var d = from; d <= metric!.length; d += 3) {
      final gap = (metric!.getTangentForOffset(d)!.position - spot).distance;
      if (gap < near) {
        near = gap;
        best = d;
      }
    }
    return best;
  }

  double along(double v) {
    if (legs.length < 2) return 0;
    final u = v.clamp(0.0, 1.0) * (legs.length - 1);
    final k = math.min(u.floor(), legs.length - 2);
    return ui.lerpDouble(legs[k], legs[k + 1], u - k)!;
  }

  static Path _through(List<Offset> p, bool closed) {
    final path = Path();
    if (p.isEmpty) return path;
    path.moveTo(p.first.dx, p.first.dy);
    final n = p.length;
    Offset at(int i) => closed ? p[(i + n) % n] : p[i.clamp(0, n - 1)];
    for (var i = 0; i < (closed ? n : n - 1); i++) {
      final a = at(i), b = at(i + 1);
      final c = a + (b - at(i - 1)) / 6, d = b - (at(i + 2) - a) / 6;
      path.cubicTo(c.dx, c.dy, d.dx, d.dy, b.dx, b.dy);
    }
    return closed ? (path..close()) : path;
  }

  List<Offset> _points(Object? value) => [
    if (value case final List<Object?> all)
      for (final p in all)
        if (p case [final num a, final num b])
          place(a.toDouble(), b.toDouble()),
  ];

  ui.Picture _draw() {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)..clipRect(Offset.zero & size);
    _fill(canvas, Path()..addRect(Offset.zero & size), base);
    for (final t in terrain.take(16)) {
      final kind = _read(t.text('kind'));
      final area = _points(t['area']);
      if (area.length > 2) {
        _fill(canvas, _through(area, true), kind);
      }
      final line = _points(t['line']);
      if (line.length > 1) {
        final path = _through(line, false);
        final wide = t.number('wide', 14);
        canvas
          ..drawPath(path, _stroke(kind.edge, wide + 6))
          ..drawPath(path, _stroke(kind.color, wide));
      }
    }
    return recorder.endRecording();
  }

  static Paint _stroke(Color color, double wide) => Paint()
    ..style = PaintingStyle.stroke
    ..strokeJoin = StrokeJoin.round
    ..strokeCap = StrokeCap.round
    ..strokeWidth = wide
    ..color = color;

  void _fill(Canvas canvas, Path path, GroundKind kind) {
    canvas
      ..drawPath(path, _stroke(kind.edge, 7))
      ..drawPath(path, Paint()..color = kind.color);
    if (kind == GroundKind.water) {
      water.add(path);
      return;
    }
    for (final (i, other) in water.indexed.toList()) {
      water[i] = Path.combine(PathOperation.difference, other, path);
    }
    if (kind == GroundKind.land) return;
    canvas
      ..save()
      ..clipPath(path);
    final box = path.getBounds().intersect(Offset.zero & size);
    final gap = kind == GroundKind.hills ? 34.0 : 19.0;
    var seed = 0;
    for (var y = box.top + gap / 2; y < box.bottom + gap / 2; y += gap * .8) {
      seed++;
      for (
        var x = box.left + (seed.isEven ? gap / 2 : 0);
        x < box.right + gap;
        x += gap
      ) {
        final n = (x * 3.1 + y * 7.7).round();
        final p = Offset(x + n % 7 - 3, y + n % 5 - 2);
        if (!path.contains(p)) continue;
        if (spots.any((s) => (s - p).distance < 20)) continue;
        _mark(canvas, kind, p, n);
      }
    }
    canvas.restore();
  }

  void _mark(Canvas canvas, GroundKind kind, Offset p, int n) {
    final dark = Color.lerp(kind.color, const Color(0xff1f2a20), .42)!;
    final light = Color.lerp(kind.color, Colors.white, .28)!;
    switch (kind) {
      case GroundKind.park:
        final r = 4.5 + n % 4;
        canvas
          ..drawCircle(
            p + const Offset(1.5, 2.5),
            r,
            Paint()..color = const Color(0x33000000),
          )
          ..drawCircle(p, r, Paint()..color = dark)
          ..drawCircle(
            p - Offset(r * .25, r * .3),
            r * .6,
            Paint()..color = kind.color,
          );
      case GroundKind.hills:
        final w = 17.0 + n % 9, h = 13.0 + n % 8;
        final bump = Path()
          ..moveTo(p.dx - w, p.dy)
          ..quadraticBezierTo(p.dx - w * .3, p.dy - h * 1.5, p.dx, p.dy - h)
          ..quadraticBezierTo(p.dx + w * .5, p.dy - h * .7, p.dx + w, p.dy)
          ..close();
        canvas.drawPath(
          bump,
          Paint()
            ..shader = LinearGradient(
              colors: [light, dark],
            ).createShader(bump.getBounds()),
        );
      default:
        final w = 9.0 + n % 5, h = 7.0 + n % 4;
        final roof = Rect.fromCenter(center: p, width: w, height: h);
        canvas
          ..drawRect(
            roof.shift(const Offset(1.5, 2)),
            Paint()..color = const Color(0x3a000000),
          )
          ..drawRect(roof, Paint()..color = light)
          ..drawRect(
            Rect.fromLTRB(roof.left, roof.center.dy, roof.right, roof.bottom),
            Paint()..color = dark,
          );
    }
  }
}

enum GroundKind {
  land(Color(0xffd8c9a0), Color(0xfff0e4c2)),
  water(Color(0xff6ba9bd), Color(0xffb9dcdc)),
  park(Color(0xff93b578), Color(0xffbcd19f)),
  hills(Color(0xffb9a878), Color(0xffd9caa0)),
  built(Color(0xffcfa687), Color(0xffe6cbb0));

  const GroundKind(this.color, this.edge);
  final Color color, edge;
}

class GroundArt extends CustomPainter {
  GroundArt(this.ground, this.at, this.light, this.rain, this.turn);
  final Ground ground;
  final double at, rain, turn;
  final Color light;

  @override
  void paint(Canvas canvas, Size size) {
    final all = Offset.zero & size;
    canvas
      ..save()
      ..clipRect(all)
      ..drawPicture(ground.picture);
    for (final sea in ground.water) {
      final box = sea.getBounds().intersect(all);
      if (box.isEmpty) continue;
      canvas
        ..save()
        ..clipPath(sea);
      final wet = Paint()
        ..style = PaintingStyle.stroke
        ..strokeCap = StrokeCap.round
        ..strokeWidth = 1.5
        ..color = const Color(0x66ffffff);
      var k = 0;
      for (var y = box.top + 12; y < box.bottom; y += 22) {
        k++;
        for (var x = box.left + (k.isEven ? 8 : 34); x < box.right; x += 58) {
          final dx = x + 9 * wave(turn, k * .13);
          canvas.drawPath(
            Path()
              ..moveTo(dx, y)
              ..quadraticBezierTo(dx + 5, y - 5, dx + 10, y)
              ..quadraticBezierTo(dx + 15, y + 5, dx + 20, y),
            wet,
          );
        }
      }
      canvas.restore();
    }
    canvas.drawRect(
      all,
      Paint()
        ..blendMode = BlendMode.multiply
        ..color = Color.lerp(light, const Color(0xff8b98a6), rain * .8)!,
    );
    final metric = ground.metric;
    if (metric != null) {
      final here = ground.along(at);
      for (var d = 0.0; d < metric.length; d += 12) {
        final p = metric.getTangentForOffset(d)!.position;
        canvas
          ..drawCircle(p, 4, Paint()..color = const Color(0x55000000))
          ..drawCircle(
            p,
            d <= here ? 3.2 : 2.6,
            Paint()..color = d <= here ? const Color(0xffff5d3a) : Colors.white,
          );
      }
    }
    for (final (i, spot) in ground.spots.indexed) {
      final badge = ground.badges[i];
      if ((badge - spot).distance < 4) continue;
      canvas
        ..drawLine(
          spot,
          badge,
          Paint()
            ..strokeWidth = 2
            ..color = const Color(0xfffff8ea),
        )
        ..drawCircle(spot, 5, Paint()..color = const Color(0xffff5d3a));
    }
    final dim = light.computeLuminance() < .4 || rain > .5;
    for (final (name, spot) in ground.names) {
      drawWords(
        canvas,
        name,
        spot,
        type(
          15,
          book: true,
          weight: FontWeight.w600,
          color: dim ? const Color(0xfffff3d8) : const Color(0xff2f3a36),
        ).copyWith(
          fontStyle: FontStyle.italic,
          shadows: [
            Shadow(
              color: dim ? const Color(0xb0000000) : const Color(0xa0ffffff),
              blurRadius: 5,
            ),
          ],
        ),
      );
    }
    if (rain > .05) {
      for (var i = 0; i < 80; i++) {
        final x = (i * 53.7 + turn * 60) % size.width;
        final y = (i * 91.3 + turn * size.height * (12 + i % 3)) % size.height;
        canvas.drawLine(
          Offset(x, y),
          Offset(x - 3, y + 13),
          Paint()
            ..strokeWidth = 1.2
            ..color = Color.fromRGBO(235, 243, 250, .5 * rain),
        );
      }
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(GroundArt old) => true;
}
