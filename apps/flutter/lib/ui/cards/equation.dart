import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/figures.dart';
import '../haptics.dart';
import '../scene/scene_view.dart';
import '../scene/spec.dart';
import '../typography.dart';
import 'formula.dart';
import 'formula_art.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

const _tones = [
  Color(0xffffc46b),
  Color(0xff8fe0b5),
  Color(0xffff9fb4),
  Color(0xffcdb4ff),
];

class EquationCard extends StatefulWidget {
  const EquationCard({
    required this.formula,
    required this.terms,
    required this.result,
    required this.pictures,
    required this.says,
    required this.source,
    required this.values,
    required this.move,
    super.key,
  });
  final String formula, source;
  final List<Fields> terms, pictures, says;
  final Fields result, values;
  final void Function(String id, double value) move;
  @override
  State<EquationCard> createState() => _EquationCardState();
}

class _EquationCardState extends State<EquationCard> {
  late Term? term = readFormula(widget.formula);
  String? along;

  @override
  void didUpdateWidget(EquationCard old) {
    super.didUpdateWidget(old);
    if (old.formula != widget.formula) term = readFormula(widget.formula);
  }

  double low(Fields t) => t.number('min');
  double high(Fields t) => math.max(low(t) + 1e-6, t.number('max', 1));
  double now(Fields t) => widget.values
      .number(t.text('id'), t.number('value', low(t)))
      .clamp(low(t), high(t));

  Color tone(Fields t, int i) => switch (colorNamed(t.text('color'))) {
    final Color c => HSLColor.fromColor(
      c,
    ).withLightness(.74).withSaturation(.8).toColor(),
    _ => _tones[i % _tones.length],
  };

  String show(Fields t, double v) {
    if (!v.isFinite) return 'too big';
    final n = v * t.number('shown', 1);
    final text = n.toStringAsFixed(t.whole('digits'));
    final whole = text.split('.');
    final grouped = whole.first.replaceAllMapped(
      RegExp(r'(\d)(?=(\d{3})+$)'),
      (m) => '${m[1]},',
    );
    return figuresIn(
      Localizations.localeOf(context).languageCode,
      [grouped, ...whole.skip(1)].join('.'),
    );
  }

  String named(Fields t, double v) =>
      '${t.text('before')}${show(t, v)}${t.text('unit')}';

  void set(Fields t, double x, double width) {
    final u = (x / width).clamp(0.0, 1.0);
    final step = t.number('step');
    var next = low(t) + u * (high(t) - low(t));
    if (step > 0) next = (next / step).round() * step;
    next = next.clamp(low(t), high(t));
    if ((next - now(t)).abs() > (high(t) - low(t)) / 60) Haptics.selection();
    along = t.text('id');
    widget.move(t.text('id'), next);
  }

  @override
  Widget build(BuildContext context) {
    final term = this.term;
    final terms = widget.terms.take(4).toList();
    if (term == null || terms.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(28),
          child: Text(
            widget.formula,
            textAlign: TextAlign.center,
            style: type(26, book: true),
          ),
        ),
      );
    }
    final known = {for (final t in terms) t.text('id'): now(t)};
    final answer = term.at(known);
    final slot = math.max(
      0,
      terms.indexWhere((t) => t.text('id') == (along ?? '')),
    );
    final active = terms[slot];
    const sky = Color(0xff8fd6ff);
    final said = widget.says
        .where((s) => answer >= s.number('from', double.negativeInfinity))
        .lastOrNull
        ?.text('text');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.pictures.isNotEmpty) _pictures(terms, answer),
        SizedBox(
          height: 112,
          child: CustomPaint(
            painter: FormulaArt(
              term,
              widget.result.text('symbol', widget.result.text('name')),
              {
                for (final (i, t) in terms.indexed)
                  t.text('id'): (t.text('symbol', t.text('id')), tone(t, i)),
              },
              sky,
            ),
          ),
        ),
        Expanded(
          child: LayoutBuilder(
            builder: (context, box) => GestureDetector(
              behavior: HitTestBehavior.opaque,
              onPanDown: (d) =>
                  set(active, d.localPosition.dx - 34, box.maxWidth - 68),
              onPanUpdate: (d) =>
                  set(active, d.localPosition.dx - 34, box.maxWidth - 68),
              child: CustomPaint(
                painter: _Curve(
                  [
                    for (var i = 0; i <= 90; i++)
                      term.at({
                        ...known,
                        active.text('id'):
                            low(active) + (high(active) - low(active)) * i / 90,
                      }),
                  ],
                  (now(active) - low(active)) / (high(active) - low(active)),
                  answer,
                  named(widget.result, answer),
                  tone(active, slot),
                ),
              ),
            ),
          ),
        ),
        for (final (i, t) in terms.indexed) _slider(t, tone(t, i), i == slot),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 8, 24, 14),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 6,
            children: [
              if (said != null)
                Text(
                  [
                    for (final t in terms) (t.text('id'), named(t, now(t))),
                    ('result', named(widget.result, answer)),
                  ].fold(said, (s, w) => s.replaceAll('{${w.$1}}', w.$2)),
                  style: type(
                    20,
                    book: true,
                    weight: FontWeight.w500,
                    height: 1.28,
                  ),
                ),
              if (widget.source.isNotEmpty)
                Text(widget.source, style: type(14, color: cardQuiet)),
            ],
          ),
        ),
      ],
    );
  }

  Widget _pictures(List<Fields> terms, double answer) {
    final shown = [
      for (final p in widget.pictures.take(3))
        switch (terms.where((t) => t.text('id') == p.text('of')).firstOrNull) {
          final Fields t => (p, t, now(t)),
          _ => (p, widget.result, answer),
        },
    ];
    final top = shown.fold(0.0, (a, s) => math.max(a, s.$3.abs()));
    return SizedBox(
      height: 158,
      child: Row(
        children: [
          for (final (p, t, v) in shown)
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.end,
                spacing: 4,
                children: [
                  Expanded(
                    child: Follow(
                      top == 0 || !v.isFinite
                          ? 1
                          : math.sqrt(v.abs() / top).clamp(.2, 1),
                      ms: 220,
                      (context, s) => Align(
                        alignment: Alignment.bottomCenter,
                        child: Container(
                          width: 112 * s,
                          height: 112 * s,
                          decoration: const BoxDecoration(
                            shape: BoxShape.circle,
                            gradient: RadialGradient(
                              colors: [Color(0x55ffd9a0), Color(0x00ffd9a0)],
                            ),
                          ),
                          child: ThingIcon(
                            p.text('thing'),
                            color: colorNamed(p.text('color')),
                          ),
                        ),
                      ),
                    ),
                  ),
                  Text(
                    '${p.text('name')}, ${named(t, v)}',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: type(15, weight: FontWeight.w600),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _slider(Fields t, Color color, bool on) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 24),
    child: LayoutBuilder(
      builder: (context, box) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragDown: (d) => setState(() => along = t.text('id')),
        onHorizontalDragUpdate: (d) => set(t, d.localPosition.dx, box.maxWidth),
        onTapUp: (d) => set(t, d.localPosition.dx, box.maxWidth),
        child: SizedBox(
          height: 48,
          child: Column(
            mainAxisAlignment: MainAxisAlignment.spaceEvenly,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      t.text('name'),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: type(15, color: on ? Colors.white : cardQuiet),
                    ),
                  ),
                  Text(
                    named(t, now(t)),
                    style: type(15, weight: FontWeight.w700, color: color),
                  ),
                ],
              ),
              CustomPaint(
                size: Size(box.maxWidth, 16),
                painter: _Track((now(t) - low(t)) / (high(t) - low(t)), color),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

class _Track extends CustomPainter {
  _Track(this.v, this.color);
  final double v;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    final y = size.height / 2, end = size.width - 8;
    final x = 8 + (end - 8) * v;
    final line = Paint()
      ..strokeWidth = 4
      ..strokeCap = StrokeCap.round;
    canvas
      ..drawLine(
        Offset(8, y),
        Offset(end, y),
        line..color = const Color(0x38ffffff),
      )
      ..drawLine(Offset(8, y), Offset(x, y), line..color = color)
      ..drawCircle(Offset(x, y), 8, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Track old) => old.v != v || old.color != color;
}

class _Curve extends CustomPainter {
  _Curve(this.points, this.at, this.answer, this.label, this.tone);
  final List<double> points;
  final double at, answer;
  final String label;
  final Color tone;
  @override
  void paint(Canvas canvas, Size size) {
    final real = points.where((p) => p.isFinite).toList();
    if (real.isEmpty) return;
    var least = real.reduce(math.min);
    final most = real.reduce(math.max);
    if (least > 0 && least < most * .3) least = 0;
    final span = math.max(most - least, 1e-9);
    final base = size.height - 12, top = 40.0;
    Offset spot(double u, double v) => Offset(
      34 + (size.width - 68) * u,
      base - (base - top) * ((v - least) / span).clamp(0, 1),
    );
    final whole = Path(), done = Path();
    var open = false, lit = false;
    for (final (i, v) in points.indexed) {
      final u = i / (points.length - 1);
      if (!v.isFinite) {
        open = lit = false;
        continue;
      }
      final p = spot(u, v);
      open ? whole.lineTo(p.dx, p.dy) : whole.moveTo(p.dx, p.dy);
      open = true;
      if (u > at) continue;
      lit ? done.lineTo(p.dx, p.dy) : done.moveTo(p.dx, p.dy);
      lit = true;
    }
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 3;
    canvas.drawPath(whole, line..color = const Color(0x40ffffff));
    if (answer.isFinite && lit) {
      final p = spot(at, answer);
      done.lineTo(p.dx, p.dy);
      final area = Path.from(done)
        ..lineTo(p.dx, base)
        ..lineTo(34, base)
        ..close();
      canvas
        ..drawPath(
          area,
          Paint()
            ..shader = LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [tone.withValues(alpha: .5), tone.withValues(alpha: .04)],
            ).createShader(Offset.zero & size),
        )
        ..drawPath(done, line..color = tone)
        ..drawCircle(p, 24, glowPaint(tone, 13, .8))
        ..drawCircle(p, 12, Paint()..color = Colors.white);
      drawWords(
        canvas,
        label,
        p - const Offset(0, 28),
        type(17, weight: FontWeight.w700),
        within: Rect.fromLTRB(18, 0, size.width - 18, size.height),
      );
    }
  }

  @override
  bool shouldRepaint(_Curve old) => true;
}
