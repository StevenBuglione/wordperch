import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/figures.dart';
import '../hand_speed.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'vessel.dart';

class CookAlong extends StatefulWidget {
  const CookAlong({
    required this.steps,
    required this.at,
    required this.serves,
    required this.base,
    required this.ingredients,
    required this.move,
    super.key,
  });
  final List<Fields> steps, ingredients;
  final int at, serves, base;
  final ValueChanged<int> move;
  @override
  State<CookAlong> createState() => _CookAlongState();
}

class _CookAlongState extends State<CookAlong> {
  Timer? clock;
  final spent = <int, double>{};
  int running = -1;

  @override
  void dispose() {
    clock?.cancel();
    super.dispose();
  }

  List<Fields> inside(int i) => [
    for (final name in widget.steps[i].words('in'))
      ...widget.ingredients.where((g) => g.text('name') == name).take(1),
  ];

  Set<String> fresh(int i) => widget.steps[i]
      .words('in')
      .toSet()
      .difference(i == 0 ? const {} : widget.steps[i - 1].words('in').toSet());

  double total(int i) => widget.steps[i].number('minutes') * 60;

  void toggle() {
    Haptics.press();
    clock?.cancel();
    if (running == widget.at) {
      setState(() => running = -1);
      return;
    }
    final i = running = widget.at;
    if ((spent[i] ?? 0) >= total(i)) spent[i] = 0;
    setState(() {});
    clock = Timer.periodic(const Duration(milliseconds: 100), (timer) {
      setState(() => spent[i] = math.min(total(i), (spent[i] ?? 0) + 6));
      if (spent[i]! >= total(i)) {
        timer.cancel();
        setState(() => running = -1);
      }
    });
  }

  void go(int by) {
    final next = widget.at + by;
    if (next < 0 || next >= widget.steps.length) return;
    Haptics.selection();
    widget.move(next);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final i = widget.at.clamp(0, widget.steps.length - 1);
      final f = widget.steps[i];
      final timed = total(i) > 0;
      final left = total(i) - (spent[i] ?? 0);
      final away = running >= 0 && running != i;
      final words = f.text('text').replaceAllMapped(
        RegExp(r'\{(\d+(?:\.\d+)?)\}'),
        (m) {
          final n = double.parse(m[1]!) * widget.serves / widget.base;
          return n < 10 && n % 1 != 0
              ? figuresIn(
                  Localizations.localeOf(context).languageCode,
                  n.toStringAsFixed(1),
                )
              : '${n.round()}';
        },
      );
      return HandDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragEnd: (d) {
          final v = d.velocity.pixelsPerSecond.dx;
          if (v.abs() > 120) go(v < 0 ? 1 : -1);
        },
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              height: box.maxHeight * .46,
              child: GestureDetector(
                onTap: timed ? toggle : null,
                child: TweenAnimationBuilder<double>(
                  key: ValueKey(i),
                  tween: Tween(begin: 0, end: 1),
                  duration: motion(context, 1100),
                  builder: (context, drop, _) => Follow(
                    f.number('heat').clamp(0, 1),
                    ms: 1200,
                    (context, heat) => Ambient(
                      seconds: 6,
                      builder: (context, turn, _) => CustomPaint(
                        size: Size.infinite,
                        painter: VesselArt(
                          f.text('vessel', 'pot'),
                          inside(i),
                          fresh(i),
                          drop,
                          heat,
                          turn,
                        ),
                        foregroundPainter: timed
                            ? _Dial(
                                (spent[i] ?? 0) / total(i),
                                _clock(left),
                                left <= 0
                                    ? 'Ready'
                                    : running == i
                                    ? 'Tap to pause'
                                    : 'Tap to start',
                              )
                            : null,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(26, 6, 26, 6),
              child: Wrap(
                spacing: 14,
                runSpacing: 4,
                children: [
                  for (final g in inside(i))
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: 6,
                      children: [
                        DecoratedBox(
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: VesselArt.tone(g),
                          ),
                          child: const SizedBox.square(dimension: 9),
                        ),
                        Text(
                          g.text('name'),
                          style: type(
                            14,
                            weight: FontWeight.w600,
                            color: fresh(i).contains(g.text('name'))
                                ? Colors.white
                                : cardQuiet,
                          ),
                        ),
                      ],
                    ),
                ],
              ),
            ),
            Expanded(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(26, 8, 26, 0),
                child: AnimatedSwitcher(
                  duration: motion(context, 420),
                  child: Align(
                    key: ValueKey('$i$words'),
                    alignment: Alignment.topLeft,
                    child: Text(
                      words,
                      style: type(
                        27,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.24,
                        optical: true,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (away)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Text(
                  '${widget.steps[running].text('name')}: ${_clock(total(running) - (spent[running] ?? 0))} left',
                  textAlign: TextAlign.center,
                  style: type(
                    16,
                    weight: FontWeight.w600,
                    color: const Color(0xffffc27a),
                  ),
                ),
              ),
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 12),
              child: Row(
                spacing: 12,
                children: [
                  if (i > 0)
                    RoundTap(
                      Icons.arrow_back_rounded,
                      'Last step',
                      () => go(-1),
                    ),
                  Expanded(
                    child: BigButton(
                      i == widget.steps.length - 1
                          ? 'Cook it again'
                          : 'Next, ${widget.steps[i + 1].text('name').toLowerCase()}',
                      () =>
                          i == widget.steps.length - 1 ? widget.move(0) : go(1),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      );
    },
  );

  static String _clock(double s) =>
      '${s ~/ 60}:${(s % 60).floor().toString().padLeft(2, '0')}';
}

class _Dial extends CustomPainter {
  _Dial(this.done, this.clock, this.hint);
  final double done;
  final String clock, hint;
  @override
  void paint(Canvas canvas, Size size) {
    final box = Rect.fromCenter(
      center: Offset(size.width / 2, size.height - 28),
      width: 212,
      height: 52,
    );
    final pill = RRect.fromRectAndRadius(box, const Radius.circular(26));
    canvas
      ..drawRRect(pill, Paint()..color = const Color(0xeb1c1511))
      ..save()
      ..clipRRect(pill)
      ..drawRect(
        Rect.fromLTWH(box.left, box.top, box.width * done, box.height),
        Paint()..color = const Color(0x70ffa04d),
      )
      ..restore()
      ..drawRRect(
        pill,
        Paint()
          ..style = PaintingStyle.stroke
          ..color = const Color(0x40ffe3cc),
      );
    drawWords(
      canvas,
      clock,
      box.centerLeft + const Offset(52, 0),
      type(24, weight: FontWeight.w700, tracking: -.6, height: 1),
    );
    drawWords(
      canvas,
      hint,
      box.centerRight - const Offset(62, 0),
      type(15, weight: FontWeight.w500, color: const Color(0xfff3e6da)),
    );
  }

  @override
  bool shouldRepaint(_Dial old) =>
      old.done != done || old.clock != clock || old.hint != hint;
}
