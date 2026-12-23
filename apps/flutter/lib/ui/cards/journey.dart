import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_outline.dart';

const _coast = <List<(double, double)>>[
  [
    (-9.3, 38.7),
    (-8.8, 43.2),
    (-1.8, 43.4),
    (-1.2, 46),
    (-4.7, 48.3),
    (-1.6, 48.7),
    (-1.8, 49.7),
    (1.6, 50.8),
    (4.2, 52),
    (4.9, 53.3),
    (8.4, 53.7),
    (8.6, 57),
    (10.6, 57.6),
    (10.2, 55),
    (12.5, 54.4),
    (14.3, 54),
    (18.5, 54.8),
    (21, 55.3),
    (21.3, 57.4),
    (24.2, 57.2),
    (24, 59.2),
    (30, 60),
    (42, 60),
    (42, 46.8),
    (38.5, 47.2),
    (35, 46.2),
    (36.4, 45.2),
    (33.5, 44.5),
    (32.6, 45.6),
    (30.6, 46.2),
    (29.7, 45),
    (28.6, 43.8),
    (27.7, 42.5),
    (28.9, 41.3),
    (26.3, 40.8),
    (23.8, 40.3),
    (23, 39.2),
    (24, 37.8),
    (22.8, 36.5),
    (21.4, 37.6),
    (19.5, 40.4),
    (19.4, 41.9),
    (15.2, 44.1),
    (13.7, 45.6),
    (12.3, 45.2),
    (12.4, 44.2),
    (14, 42.4),
    (16, 41.8),
    (18.4, 40.1),
    (16.8, 40.4),
    (16.4, 38.6),
    (15.7, 38),
    (15.3, 40.2),
    (12.4, 41.7),
    (10.3, 43.4),
    (8.8, 44.4),
    (6.5, 43.1),
    (3.1, 43.2),
    (3.2, 41.8),
    (.2, 40),
    (-.4, 38.3),
    (-2.2, 36.8),
    (-5.4, 36.1),
    (-6.4, 36.8),
    (-8.9, 37),
  ],
  [
    (-5.6, 50.1),
    (-3, 50.7),
    (1.3, 51.1),
    (.8, 51.5),
    (1.7, 52.6),
    (.2, 53),
    (-.2, 54.3),
    (-1.6, 55.5),
    (-3, 56),
    (-1.9, 57.5),
    (-4, 57.7),
    (-3.1, 58.6),
    (-5, 58.6),
    (-6.2, 56.7),
    (-4.8, 55.3),
    (-3.1, 54.9),
    (-2.9, 53.5),
    (-4.6, 53.2),
    (-4.2, 52.4),
    (-5.2, 51.8),
    (-3, 51.4),
    (-4.4, 51.1),
  ],
  [
    (-9.9, 51.6),
    (-6.3, 52.2),
    (-6, 53.6),
    (-5.6, 54.6),
    (-7.3, 55.3),
    (-8.5, 54.3),
    (-10, 54.2),
    (-9.2, 53.1),
  ],
  [
    (5.3, 59),
    (7.2, 58),
    (10.6, 59.2),
    (11.8, 57.6),
    (12.9, 55.5),
    (14.3, 55.6),
    (16.5, 56.6),
    (18.6, 59.4),
    (18.8, 61),
    (5, 61),
  ],
  [
    (26.2, 40.1),
    (29, 41),
    (31.4, 41.2),
    (35.1, 42),
    (38.4, 41),
    (42, 41.5),
    (42, 34),
    (36, 34),
    (36, 36.6),
    (32.4, 36.2),
    (30.5, 36.8),
    (27.5, 36.8),
    (26.4, 38.4),
  ],
  [
    (-6, 35.7),
    (-2, 35.2),
    (3, 36.8),
    (9.8, 37.2),
    (11, 35),
    (10.3, 33),
    (-10, 33),
  ],
  [(12.5, 38), (15.5, 38.2), (15.1, 36.8)],
  [(8.3, 39), (9.6, 39.2), (9.6, 41), (8.3, 40.8)],
  [(8.6, 41.5), (9.5, 41.6), (9.4, 42.9), (8.7, 42.5)],
];

class Journey extends StatefulWidget {
  const Journey({
    required this.stops,
    required this.chapter,
    this.title = 'Where the story is',
    this.linked = true,
    super.key,
  });
  final List<Stop> stops;
  final int chapter;
  final String title;
  final bool linked;
  @override
  State<Journey> createState() => _JourneyState();
}

class _JourneyState extends State<Journey> {
  late bool whole = !widget.linked;

  @override
  Widget build(BuildContext context) {
    final stops = widget.stops;
    final reached = stops.where((s) => s.chapter <= widget.chapter).toList();
    final latest = reached.where((s) => !s.hidden).lastOrNull;
    return CardShell(
      title: widget.title,
      padding: const EdgeInsets.fromLTRB(0, 16, 0, 0),
      trailing: Semantics(
        button: true,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () {
            Haptics.select();
            setState(() => whole = !whole);
          },
          child: Padding(
            padding: const EdgeInsets.only(left: 12, bottom: 12),
            child: Pill(
              whole
                  ? 'Zoom in'
                  : widget.linked
                  ? 'Whole trip'
                  : 'Whole map',
            ),
          ),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: 40,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 18),
              child: AnimatedSwitcher(
                duration: motion(context, 260),
                child: Align(
                  key: ValueKey(latest?.name),
                  alignment: Alignment.topLeft,
                  child: Text(
                    latest == null ? '' : '${latest.name}. ${latest.note}',
                    maxLines: 2,
                    style: type(14, color: cardQuiet, height: 1.32),
                  ),
                ),
              ),
            ),
          ),
          TweenAnimationBuilder<double>(
            tween: Tween(end: whole ? 1 : 2.15),
            duration: motion(context, 900),
            curve: Curves.easeInOutCubic,
            builder: (context, zoom, _) => TweenAnimationBuilder<double>(
              tween: Tween(
                begin: 0,
                end: math.max(0, reached.length - 1).toDouble(),
              ),
              duration: motion(context, 1300),
              curve: Curves.easeInOutCubic,
              builder: (context, travel, _) => Ambient(
                seconds: 3,
                builder: (context, turn, _) => CustomPaint(
                  size: const Size(double.infinity, 270),
                  painter: _Atlas(
                    stops,
                    travel,
                    turn,
                    zoom,
                    BookTint.of(context),
                    latest?.name,
                    widget.linked,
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

class _Atlas extends CustomPainter {
  _Atlas(
    this.stops,
    this.travel,
    this.turn,
    this.zoom,
    this.tint,
    this.latest,
    this.linked,
  );
  final bool linked;
  final List<Stop> stops;
  final double travel, turn, zoom;
  final BookTint tint;
  final String? latest;

  static List<Offset>? _dots;
  static String? _drawn;

  static double _merc(double v) =>
      math.log(math.tan(math.pi / 4 + v.clamp(-80, 80) * math.pi / 360)) *
      180 /
      math.pi;

  late final _frame = _fit();

  Rect _fit() {
    var box = Rect.fromCircle(
      center: Offset(stops.first.lon, -_merc(stops.first.lat)),
      radius: 0,
    );
    for (final s in stops) {
      box = box.expandToInclude(
        Rect.fromCircle(center: Offset(s.lon, -_merc(s.lat)), radius: 0),
      );
    }
    return box;
  }

  Offset place(double lon, double lat, Size size) {
    final wide = math.max(
      math.max(_frame.width, _frame.height * size.width / size.height) * 1.5,
      7,
    );
    final scale = size.width / wide;
    return Offset(
      size.width / 2 + (lon - _frame.center.dx) * scale,
      size.height / 2 + (-_merc(lat) - _frame.center.dy) * scale,
    );
  }

  List<Offset> dots(Size size) {
    final name = '$size $_frame';
    if (_drawn == name && _dots != null) return _dots!;
    final land = Path();
    for (final shore in [..._coast, ...worldOutline]) {
      final part = Path()
        ..addPolygon([
          for (final (lon, lat) in shore) place(lon, lat, size),
        ], true);
      land.addPath(part, Offset.zero);
    }
    const step = 3.9;
    final found = <Offset>[];
    var row = 0;
    for (var y = 3.0; y < size.height; y += step * .866) {
      for (var x = row.isEven ? 3.0 : 3 + step / 2; x < size.width; x += step) {
        if (land.contains(Offset(x, y))) found.add(Offset(x, y));
      }
      row++;
    }
    _drawn = name;
    return _dots = found;
  }

  @override
  void paint(Canvas canvas, Size size) {
    canvas.clipRect(Offset.zero & size);
    if (stops.isEmpty) return;
    final flat = [for (final s in stops) place(s.lon, s.lat, size)];
    final step = travel.floor().clamp(0, flat.length - 1);
    final here = Offset.lerp(
      flat[step],
      flat[math.min(step + 1, flat.length - 1)],
      travel - step,
    )!;
    final shift = Offset(
      (size.width / 2 - here.dx * zoom).clamp(size.width * (1 - zoom), 0),
      (size.height / 2 - here.dy * zoom).clamp(size.height * (1 - zoom), 0),
    );
    canvas.save();
    canvas.translate(shift.dx, shift.dy);
    canvas.scale(zoom);
    canvas.drawPoints(
      ui.PointMode.points,
      dots(size),
      Paint()
        ..color = const Color(0x4dffffff)
        ..strokeWidth = 1.75 / math.pow(zoom, .35)
        ..strokeCap = StrokeCap.round,
    );
    canvas.restore();
    final points = [for (final p in flat) p * zoom + shift];
    final whole = travel.floor();
    final part = travel - whole;
    var head = linked ? points.first : here * zoom + shift;
    for (var i = 0; linked && i < points.length - 1 && i <= whole; i++) {
      final portion = i < whole ? 1.0 : part;
      if (portion <= 0) break;
      final a = points[i], b = points[i + 1];
      final normal = Offset((b - a).dy, -(b - a).dx) * .16;
      final leg = Path()
        ..moveTo(a.dx, a.dy)
        ..quadraticBezierTo(
          (a.dx + b.dx) / 2 + normal.dx,
          (a.dy + b.dy) / 2 + normal.dy,
          b.dx,
          b.dy,
        );
      for (final metric in leg.computeMetrics()) {
        final drawn = metric.extractPath(0, metric.length * portion);
        canvas.drawPath(
          drawn,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 7
            ..color = tint.accent.withValues(alpha: .22)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5),
        );
        final color = stops[i + 1].sea ? const Color(0xff7fd0ff) : tint.glow;
        final ink = Paint()
          ..style = PaintingStyle.stroke
          ..strokeCap = StrokeCap.round
          ..strokeWidth = 2.1
          ..color = color;
        if (stops[i + 1].sea) {
          final reach = metric.length * portion;
          for (var d = 0.0; d < reach; d += 7) {
            canvas.drawPath(metric.extractPath(d, math.min(d + 3, reach)), ink);
          }
        } else {
          canvas.drawPath(drawn, ink);
        }
        head =
            metric.getTangentForOffset(metric.length * portion)?.position ??
            head;
      }
    }
    final taken = <Rect>[];
    final shown = [
      for (var i = 0; i < stops.length && i <= travel + .02; i++)
        if (!stops[i].hidden) i,
    ];
    for (final i in shown) {
      canvas.drawCircle(points[i], 5, Paint()..color = Colors.white);
      canvas.drawCircle(points[i], 2.8, Paint()..color = tint.accent);
    }
    for (final i in shown.reversed) {
      final stop = stops[i];
      final strong = stop.name == latest;
      final label = TextPainter(
        text: TextSpan(
          text: stop.name,
          style:
              type(
                strong ? 15 : 13,
                weight: strong ? FontWeight.w700 : FontWeight.w500,
                color: strong ? Colors.white : const Color(0xffd8d3d8),
                height: 1.1,
              ).copyWith(
                shadows: const [Shadow(blurRadius: 7), Shadow(blurRadius: 3)],
              ),
        ),
        textDirection: ui.TextDirection.ltr,
      )..layout();
      final left = stop.left || points[i].dx + label.width + 16 > size.width;
      final at =
          points[i] + Offset(left ? -label.width - 11 : 11, -label.height / 2);
      final box = at & label.size;
      if (taken.any(box.inflate(2).overlaps)) continue;
      taken.add(box);
      label.paint(canvas, at);
    }
    canvas.drawCircle(
      head,
      6 + 16 * turn,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.6
        ..color = tint.glow.withValues(alpha: (1 - turn) * .8),
    );
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0xff1b1518),
            Color(0x001b1518),
            Color(0x00151316),
            Color(0xff151316),
          ],
          stops: [0, .1, .86, 1],
        ).createShader(Offset.zero & size),
    );
  }

  @override
  bool shouldRepaint(_Atlas old) => true;
}
