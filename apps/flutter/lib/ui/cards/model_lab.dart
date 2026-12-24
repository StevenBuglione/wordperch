import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_painter.dart';
import '../scene/scene_view.dart';
import '../scene/shape.dart';
import '../scene/spec.dart';
import '../scene/things.dart';
import '../typography.dart';
import 'model_engine.dart';
import 'models.dart';
import 'recap.dart';

class ModelLab extends StatefulWidget {
  const ModelLab({
    required this.model,
    required this.dials,
    required this.guess,
    required this.setDials,
    required this.setGuess,
    required this.finished,
    super.key,
  });
  final Fields model;
  final List<double> dials;
  final double guess;
  final ValueChanged<List<double>> setDials;
  final ValueChanged<double> setGuess;
  final VoidCallback finished;
  @override
  State<ModelLab> createState() => _ModelLabState();
}

class _ModelLabState extends State<ModelLab>
    with SingleTickerProviderStateMixin {
  final repaint = ValueNotifier(0);
  late final Ticker ticker = createTicker(tick);
  late Engine engine = Engine.of(model.text('kind'), widget.dials);
  late final last = model.whole('steps', 10).clamp(3, 20);
  final trail = <double>[];
  Duration before = Duration.zero;
  double clock = 0;
  int round = 0;
  bool running = false;

  Fields get model => widget.model;

  @override
  void initState() {
    super.initState();
    ticker.start();
  }

  @override
  void didUpdateWidget(ModelLab old) {
    super.didUpdateWidget(old);
    if (!running && old.dials.join() != widget.dials.join()) reset();
  }

  @override
  void dispose() {
    ticker.dispose();
    repaint.dispose();
    super.dispose();
  }

  void reset() => setState(() {
    round = 0;
    clock = 0;
    running = false;
    trail.clear();
    engine = Engine.of(model.text('kind'), widget.dials);
  });

  void run() {
    Haptics.press();
    reset();
    setState(() {
      running = true;
      trail.add(engine.value);
    });
  }

  void tick(Duration now) {
    final dt = math.min((now - before).inMicroseconds / 1e6, .05);
    before = now;
    engine.move(dt);
    if (running) {
      final old = clock;
      clock += dt;
      if (old < .35 && clock >= .35) engine.act();
      if (clock > 1) {
        clock = 0;
        engine.step();
        setState(() {
          round++;
          trail.add(engine.value);
          if (round >= last) {
            running = false;
            widget.finished();
          }
        });
      }
    }
    repaint.value++;
  }

  @override
  Widget build(BuildContext context) {
    final done = round >= last;
    final near = (engine.value - widget.guess).abs() < .12;
    final unit = model.text('unit', 'Round');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 16,
      children: [
        ClipRRect(
          borderRadius: BorderRadius.circular(32),
          child: SizedBox(
            height: 280,
            child: Stack(
              fit: StackFit.expand,
              children: [
                SceneView(model['scene']),
                const ColoredBox(color: Color(0x59000000)),
                CustomPaint(painter: _Crowd(engine, model, repaint)),
                Positioned(
                  left: 14,
                  top: 14,
                  child: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 13,
                      vertical: 7,
                    ),
                    decoration: BoxDecoration(
                      color: const Color(0xb3000000),
                      borderRadius: BorderRadius.circular(20),
                    ),
                    child: Text(
                      '${unit[0].toUpperCase()}${unit.substring(1)} $round of $last',
                      style: type(14.5, weight: FontWeight.w600),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        _Guess(
          label: done ? 'Your guess, and what happened' : model.text('ask'),
          low: model.text('low'),
          high: model.text('high'),
          value: widget.guess,
          trail: trail,
          steps: last,
          change: running || done ? null : widget.setGuess,
        ),
        AnimatedSize(
          duration: motion(context, 360),
          curve: curve,
          alignment: Alignment.topCenter,
          child: done
              ? Reveal(
                  '${near ? 'You called it.' : 'Not quite where you put it.'} '
                  '${model.text('why')}',
                  style: type(17, height: 1.4),
                )
              : const SizedBox(width: double.infinity),
        ),
        Row(
          spacing: 14,
          children: [
            for (final (i, d) in model.rows('dials').take(2).indexed)
              Expanded(
                child: ModelDial(
                  d,
                  widget.dials.elementAtOrNull(i) ?? .5,
                  (v) => widget.setDials([
                    for (final (k, old) in widget.dials.indexed)
                      k == i ? v : old,
                  ]),
                ),
              ),
          ],
        ),
        BigButton(
          running
              ? 'Watching'
              : done
              ? 'Try again'
              : 'Run it',
          running
              ? () {}
              : done
              ? reset
              : run,
          quiet: running,
        ),
      ],
    );
  }
}

class ModelDial extends StatelessWidget {
  const ModelDial(this.dial, this.value, this.change, {super.key});
  final Fields dial;
  final double value;
  final ValueChanged<double> change;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.fromLTRB(16, 13, 16, 13),
    decoration: BoxDecoration(
      color: const Color(0x1fffffff),
      borderRadius: BorderRadius.circular(24),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          dial.text('label'),
          maxLines: 2,
          style: type(15.5, weight: FontWeight.w600),
        ),
        LayoutBuilder(
          builder: (context, box) {
            void pick(double dx) => change((dx / box.maxWidth).clamp(0, 1));
            return Semantics(
              slider: true,
              label: dial.text('label'),
              value: '${(value * 100).round()} percent',
              onIncrease: () => change((value + .1).clamp(0, 1)),
              onDecrease: () => change((value - .1).clamp(0, 1)),
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTapDown: (d) => pick(d.localPosition.dx),
                onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
                child: SizedBox(
                  height: 44,
                  child: Center(
                    child: Container(
                      height: 9,
                      alignment: Alignment.centerLeft,
                      decoration: BoxDecoration(
                        color: const Color(0x33ffffff),
                        borderRadius: BorderRadius.circular(5),
                      ),
                      child: FractionallySizedBox(
                        widthFactor: math.max(.05, value),
                        child: Container(
                          decoration: BoxDecoration(
                            color: Colors.white,
                            borderRadius: BorderRadius.circular(5),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            );
          },
        ),
        Row(
          children: [
            Text(
              dial.text('low'),
              style: type(13, color: const Color(0xb3ffffff)),
            ),
            const Spacer(),
            Text(
              dial.text('high'),
              style: type(13, color: const Color(0xb3ffffff)),
            ),
          ],
        ),
      ],
    ),
  );
}

class _Guess extends StatelessWidget {
  const _Guess({
    required this.label,
    required this.low,
    required this.high,
    required this.value,
    required this.trail,
    required this.steps,
    required this.change,
  });
  final String label, low, high;
  final double value;
  final List<double> trail;
  final int steps;
  final ValueChanged<double>? change;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 8,
    children: [
      Text(label, style: type(17, weight: FontWeight.w600)),
      LayoutBuilder(
        builder: (context, box) {
          void pick(double dy) {
            final next = (1 - dy / 118).clamp(.02, .98);
            if ((next * 20).round() != (value * 20).round()) {
              Haptics.selection();
            }
            change?.call(next);
          }

          return Semantics(
            slider: true,
            label: label,
            value: '${(value * 100).round()} percent',
            onIncrease: () => change?.call((value + .05).clamp(0, 1)),
            onDecrease: () => change?.call((value - .05).clamp(0, 1)),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapDown: (d) => pick(d.localPosition.dy),
              onVerticalDragUpdate: (d) => pick(d.localPosition.dy),
              child: CustomPaint(
                size: Size(box.maxWidth, 118),
                painter: _Chart(value, trail, steps, low, high, trail.length),
              ),
            ),
          );
        },
      ),
    ],
  );
}

class _Chart extends CustomPainter {
  _Chart(this.guess, this.trail, this.steps, this.low, this.high, this.seen);
  final double guess;
  final List<double> trail;
  final int steps, seen;
  final String low, high;

  void words(Canvas canvas, String text, Offset at, Color color) {
    final p = TextPainter(
      text: TextSpan(
        text: text,
        style: type(13, color: color),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    p.paint(canvas, at);
  }

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(
      RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(22)),
      Paint()..color = const Color(0x1affffff),
    );
    words(canvas, high, const Offset(14, 9), const Color(0xb3ffffff));
    words(canvas, low, Offset(14, size.height - 26), const Color(0xb3ffffff));
    final y = size.height * (1 - guess);
    for (var x = 12.0; x < size.width - 26; x += 11) {
      canvas.drawLine(
        Offset(x, y),
        Offset(x + 5.5, y),
        Paint()
          ..color = const Color(0xffffb79b)
          ..strokeWidth = 2.4
          ..strokeCap = StrokeCap.round,
      );
    }
    canvas.drawCircle(
      Offset(size.width - 16, y),
      9,
      Paint()..color = const Color(0xffffb79b),
    );
    if (trail.isEmpty) return;
    Offset spot(int i) => Offset(
      14 + (size.width - 44) * i / steps,
      size.height * (1 - trail[i].clamp(.02, .98)),
    );
    final line = Path()..moveTo(spot(0).dx, spot(0).dy);
    for (var i = 1; i < trail.length; i++) {
      line.lineTo(spot(i).dx, spot(i).dy);
    }
    canvas
      ..drawPath(
        line,
        Paint()
          ..color = Colors.white
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3.4
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round,
      )
      ..drawCircle(spot(trail.length - 1), 6, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Chart old) => old.guess != guess || old.seen != seen;
}

class _Crowd extends CustomPainter {
  _Crowd(this.engine, this.model, Listenable repaint)
    : one = _look(model, 'thing', 'coin'),
      two = _look(model, 'rival', 'bird'),
      super(repaint: repaint);
  final Engine engine;
  final Fields model;
  final (List<(String, String)>, Rect, Color) one, two;

  static (List<(String, String)>, Rect, Color) _look(
    Fields model,
    String key,
    String otherwise,
  ) {
    final made = switch (model[key]) {
      final Map<Object?, Object?> m => m.cast<String, Object?>(),
      _ => <String, Object?>{'kind': model[key]},
    };
    final own = [
      for (final p in made.rows('parts')) (p.text('tone', 'a'), p.text('d')),
    ];
    final look = looks[made.text('kind')] ?? looks[otherwise]!;
    final parts = own.isEmpty ? look.parts : own;
    return (
      parts,
      parts
          .map((p) => shape(p.$2).getBounds())
          .reduce((a, b) => a.expandToInclude(b)),
      Color(look.color),
    );
  }

  @override
  void paint(Canvas canvas, Size size) {
    final from = colorNamed(model.text('fromColor')) ?? const Color(0xfff0e6cf);
    final to = colorNamed(model.text('toColor')) ?? const Color(0xff8c4a3a);
    final wide = size.width * .062 * model.number('size', 1).clamp(.5, 2);
    for (final a in engine.agents) {
      if (a.shown <= 0) continue;
      final (parts, box, color) = a.second ? two : one;
      final scale = wide / box.longestSide * 1.5 * a.shown;
      canvas
        ..save()
        ..translate(a.at.dx * size.width, a.at.dy * size.height)
        ..rotate(math.sin(a.way) * .22)
        ..scale(math.cos(a.way) < 0 ? -scale : scale, scale)
        ..translate(-box.center.dx, -box.center.dy);
      paintParts(
        canvas,
        parts,
        a.second ? color : Color.lerp(from, to, a.trait)!,
        null,
      );
      canvas.restore();
    }
  }

  @override
  bool shouldRepaint(_Crowd old) => old.engine != engine;
}
