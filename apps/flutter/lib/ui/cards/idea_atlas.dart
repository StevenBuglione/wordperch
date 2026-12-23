import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class IdeaAtlas extends StatefulWidget {
  const IdeaAtlas({
    required this.notes,
    required this.links,
    required this.guesses,
    required this.answer,
    super.key,
  });
  final List<Fields> notes, links, guesses;
  final void Function(int guess, bool keep) answer;
  @override
  State<IdeaAtlas> createState() => _IdeaAtlasState();
}

class _IdeaAtlasState extends State<IdeaAtlas>
    with SingleTickerProviderStateMixin {
  late final spark = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
    value: 1,
  );
  final kept = <int>{};
  int at = 0, fresh = -1;
  String? open;

  @override
  void dispose() {
    spark.dispose();
    super.dispose();
  }

  void decide(bool keep) {
    Haptics.commit();
    final i = at;
    setState(() {
      if (keep) kept.add(i);
      fresh = i;
      at++;
      open = null;
    });
    spark.duration = motion(context, 1500);
    if (keep) spark.forward(from: 0);
    widget.answer(i, keep);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final sky = Size(box.maxWidth, box.maxHeight - 226);
      Offset spot(Fields f) =>
          Offset(f.number('x') * sky.width, f.number('y') * sky.height);
      final more = at < widget.guesses.length;
      final g = more ? widget.guesses[at] : null;
      final seen = open == null
          ? null
          : widget.notes.firstWhere((n) => n.text('id') == open);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: sky.height,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned.fill(
                  child: AnimatedBuilder(
                    animation: spark,
                    builder: (context, _) => Ambient(
                      seconds: 7,
                      builder: (context, turn, _) => CustomPaint(
                        painter: _Sky(
                          widget.notes,
                          widget.links,
                          widget.guesses,
                          kept,
                          at,
                          fresh,
                          spark.value,
                          turn,
                          spot,
                          g == null ? const {} : {g.text('from'), g.text('to')},
                        ),
                      ),
                    ),
                  ),
                ),
                for (final n in widget.notes)
                  Positioned(
                    left: spot(n).dx - 24,
                    top: spot(n).dy - 24,
                    child: Semantics(
                      button: true,
                      label: n.text('text'),
                      child: GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onTap: () {
                          Haptics.select();
                          setState(
                            () => open = open == n.text('id')
                                ? null
                                : n.text('id'),
                          );
                        },
                        child: const SizedBox.square(dimension: 48),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 4, 24, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: AnimatedSwitcher(
                      duration: motion(context, 420),
                      child: Align(
                        key: ValueKey('$at$open'),
                        alignment: Alignment.topLeft,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          spacing: 6,
                          children: [
                            Text(
                              seen != null
                                  ? seen.text('book')
                                  : g != null
                                  ? 'Do these belong together?'
                                  : 'Your map, for now',
                              style: type(
                                15,
                                weight: FontWeight.w600,
                                color: seen == null
                                    ? cardQuiet
                                    : HSLColor.fromAHSL(
                                        1,
                                        seen.number('hue'),
                                        .8,
                                        .76,
                                      ).toColor(),
                              ),
                            ),
                            Text(
                              seen != null
                                  ? seen.text('text')
                                  : g != null
                                  ? g.text('why')
                                  : 'You kept ${kept.length} of ${widget.guesses.length}. Tap any star to read the note behind it.',
                              style: type(
                                21,
                                book: true,
                                weight: FontWeight.w500,
                                height: 1.28,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  if (more)
                    Row(
                      spacing: 12,
                      children: [
                        Expanded(
                          child: BigButton(
                            'Not really',
                            () => decide(false),
                            quiet: true,
                          ),
                        ),
                        Expanded(
                          child: BigButton('Link them', () => decide(true)),
                        ),
                      ],
                    ),
                ],
              ),
            ),
          ),
        ],
      );
    },
  );
}

class _Sky extends CustomPainter {
  _Sky(
    this.notes,
    this.links,
    this.guesses,
    this.kept,
    this.at,
    this.fresh,
    this.spark,
    this.turn,
    this.spot,
    this.lit,
  );
  final List<Fields> notes, links, guesses;
  final Set<int> kept;
  final Set<String> lit;
  final int at, fresh;
  final double spark, turn;
  final Offset Function(Fields) spot;

  Color hue(Fields n) =>
      HSLColor.fromAHSL(1, n.number('hue'), .85, .7).toColor();

  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < 90; i++) {
      canvas.drawCircle(
        Offset(i * 83.1 % size.width, i * 57.7 % size.height),
        .5 + i % 3 * .4,
        Paint()
          ..color = Color.fromRGBO(
            255,
            255,
            255,
            .2 + .18 * wave(turn, i * .1),
          ),
      );
    }
    final titles = <(String, Offset, Color)>[];
    final clouds = <String, List<Offset>>{};
    for (final n in notes) {
      (clouds[n.text('book')] ??= []).add(spot(n));
    }
    for (final MapEntry(key: book, value: points) in clouds.entries) {
      final n = notes.firstWhere((n) => n.text('book') == book);
      final c = points.reduce((a, b) => a + b) / points.length.toDouble();
      canvas.drawCircle(c, 82, glowPaint(hue(n), 50, .24));
      titles.add((
        book,
        Offset(c.dx, points.map((p) => p.dy).reduce(math.min) - 31),
        Color.lerp(hue(n), Colors.white, .35)!,
      ));
    }
    Fields find(String id) => notes.firstWhere((n) => n.text('id') == id);
    Path bend(Offset a, Offset b) {
      final m = Offset.lerp(a, b, .5)!;
      final d = b - a;
      final q = m + Offset(-d.dy, d.dx) * .13;
      return Path()
        ..moveTo(a.dx, a.dy)
        ..quadraticBezierTo(q.dx, q.dy, b.dx, b.dy);
    }

    void solid(Fields l, double t, {bool bright = false}) {
      final a = find(l.text('from')), b = find(l.text('to'));
      final path = bend(spot(a), spot(b));
      final metric = path.computeMetrics().first;
      final part = metric.extractPath(0, metric.length * t);
      final shader = LinearGradient(
        colors: [hue(a), hue(b)],
      ).createShader(Rect.fromPoints(spot(a), spot(b)).inflate(1));
      canvas.drawPath(
        part,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeCap = StrokeCap.round
          ..strokeWidth = bright ? 3.4 : 1.6
          ..shader = shader,
      );
      if (bright && t < 1) {
        final p = metric.getTangentForOffset(metric.length * t)!.position;
        canvas.drawCircle(p, 17, glowPaint(Colors.white, 10));
        canvas.drawCircle(p, 4, Paint()..color = Colors.white);
      }
    }

    for (final l in links) {
      solid(l, 1);
    }
    for (final i in kept) {
      solid(guesses[i], i == fresh ? spark : 1, bright: true);
    }
    if (at < guesses.length) {
      final g = guesses[at];
      final path = bend(spot(find(g.text('from'))), spot(find(g.text('to'))));
      final metric = path.computeMetrics().first;
      for (var d = turn * 7 % 1 * 13; d < metric.length; d += 13) {
        canvas.drawCircle(
          metric.getTangentForOffset(d)!.position,
          2.3,
          glowPaint(Colors.white, 1, .55 + .4 * wave(turn * 3).abs()),
        );
      }
    }
    for (final (i, n) in notes.indexed) {
      final p = spot(n);
      final on = lit.contains(n.text('id'));
      final beat = 1 + .08 * wave(turn * 2, i * .13);
      canvas.drawCircle(
        p,
        (on ? 25 : 14) * beat,
        glowPaint(hue(n), 11, on ? 1 : .6),
      );
      canvas.drawCircle(p, on ? 8.5 : 5.5, Paint()..color = hue(n));
      canvas.drawCircle(p, on ? 4.5 : 2.5, Paint()..color = Colors.white);
    }
    final lines = <Offset>[
      for (final l in [
        ...links,
        for (final k in kept) guesses[k],
        if (at < guesses.length) guesses[at],
      ])
        ..._along(bend(spot(find(l.text('from'))), spot(find(l.text('to'))))),
    ];
    final used = <Rect>[
      for (final n in notes)
        Rect.fromCenter(center: spot(n), width: 22, height: 22),
    ];
    for (final (book, home, color) in titles) {
      _label(
        canvas,
        size,
        book,
        home,
        const [Offset.zero, Offset(0, -14), Offset(44, 0), Offset(-44, 0)],
        color,
        lines,
        used,
      );
    }
    for (final n in notes.where((n) => lit.contains(n.text('id')))) {
      _label(
        canvas,
        size,
        n.text('name'),
        spot(n),
        const [
          Offset(0, 26),
          Offset(0, -26),
          Offset(82, 0),
          Offset(-82, 0),
          Offset(66, 24),
          Offset(-66, 24),
          Offset(66, -24),
          Offset(-66, -24),
          Offset(0, 48),
        ],
        Colors.white,
        lines,
        used,
      );
    }
  }

  List<Offset> _along(Path path) {
    final metric = path.computeMetrics().firstOrNull;
    if (metric == null) return const [];
    return [
      for (var d = 0.0; d <= metric.length; d += 7)
        metric.getTangentForOffset(d)!.position,
    ];
  }

  void _label(
    Canvas canvas,
    Size size,
    String text,
    Offset home,
    List<Offset> tries,
    Color color,
    List<Offset> lines,
    List<Rect> used,
  ) {
    final painter = TextPainter(
      text: TextSpan(
        text: text,
        style: type(14.5, weight: FontWeight.w700, color: color),
      ),
      textDirection: TextDirection.ltr,
    )..layout(maxWidth: 150);
    var best = Rect.zero;
    var least = double.infinity;
    for (final (i, shift) in tries.indexed) {
      var box = Rect.fromCenter(
        center: home + shift,
        width: painter.width + 10,
        height: painter.height + 4,
      );
      box = box.shift(
        Offset(
          math.max(0, 8 - box.left) + math.min(0, size.width - 8 - box.right),
          0,
        ),
      );
      final cost =
          i +
          lines.where(box.contains).length * 6 +
          used.where((u) => u.overlaps(box)).length * 60;
      if (cost < least) {
        least = cost.toDouble();
        best = box;
      }
    }
    used.add(best);
    canvas.drawRRect(
      RRect.fromRectAndRadius(best, const Radius.circular(8)),
      glowPaint(const Color(0xff07070c), 4, .8),
    );
    painter.paint(canvas, best.topLeft + const Offset(5, 2));
  }

  @override
  bool shouldRepaint(_Sky old) => true;
}
