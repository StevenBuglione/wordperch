import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class SureDial extends StatefulWidget {
  const SureDial({required this.claims, required this.verdict, super.key});
  final List<Fields> claims;
  final String verdict;
  @override
  State<SureDial> createState() => _SureDialState();
}

class _SureDialState extends State<SureDial> {
  double sure = .75;
  int at = 0, turned = -1;
  bool? said;
  final record = <(double, bool)>[];

  bool get done => at >= widget.claims.length;

  void answer(bool yes) {
    final right = widget.claims[at].flag('real') == yes;
    Haptics.commit();
    setState(() {
      said = yes;
      record.add((sure, right));
    });
  }

  void next() => setState(() {
    at++;
    said = null;
    sure = .75;
  });

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => AnimatedSwitcher(
      duration: motion(context, 600),
      child: done
          ? _picture(box, key: const ValueKey('done'))
          : _ask(box, key: ValueKey(at)),
    ),
  );

  Widget _ask(BoxConstraints box, {required Key key}) {
    final claim = widget.claims[at];
    final right = said == null ? null : record.last.$2;
    final dial = Size(box.maxWidth, math.min(268, box.maxHeight * .4));
    void turn(Offset p) {
      if (said != null) return;
      final c = Offset(dial.width / 2, dial.height - 22);
      final a = math.atan2(c.dy - p.dy, c.dx - p.dx).clamp(0, math.pi);
      final next = .5 + (a / math.pi) * .5;
      final step = (next * 20).round();
      if (step != turned) {
        turned = step;
        Haptics.select();
      }
      setState(() => sure = step / 20);
    }

    return Column(
      key: key,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 22, 24, 6),
          child: SizedBox(
            height: 158,
            child: Align(
              alignment: Alignment.centerLeft,
              child: Text(
                claim.text('text'),
                style: type(
                  28,
                  book: true,
                  weight: FontWeight.w500,
                  height: 1.24,
                  optical: true,
                ),
              ),
            ),
          ),
        ),
        GestureDetector(
          behavior: HitTestBehavior.opaque,
          onPanDown: (d) => turn(d.localPosition),
          onPanUpdate: (d) => turn(d.localPosition),
          child: Follow(
            sure,
            ms: 160,
            (context, v) => CustomPaint(
              size: dial,
              painter: _Dial(v, right, BookTint.of(context)),
            ),
          ),
        ),
        const SizedBox(height: 14),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 24),
            child: said == null
                ? Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 12,
                    children: [
                      Expanded(child: BigButton('True', () => answer(true))),
                      Expanded(
                        child: BigButton('Not true', () => answer(false)),
                      ),
                    ],
                  )
                : Entrance(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          '${right! ? 'You were right.' : 'Not quite.'} ${claim.text('why')}',
                          style: type(17, height: 1.36),
                        ),
                        const Spacer(),
                        BigButton(
                          at == widget.claims.length - 1
                              ? 'See the pattern'
                              : 'Next',
                          next,
                        ),
                        const SizedBox(height: 12),
                      ],
                    ),
                  ),
          ),
        ),
      ],
    );
  }

  Widget _picture(BoxConstraints box, {required Key key}) {
    final felt = record.fold(0.0, (a, r) => a + r.$1) / record.length;
    final got = record.where((r) => r.$2).length / record.length;
    final gap = felt - got;
    return Column(
      key: key,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: 1),
          duration: motion(context, 1900),
          curve: Curves.easeOutCubic,
          builder: (context, t, _) => CustomPaint(
            size: Size(box.maxWidth, box.maxHeight - 190),
            painter: _Bridge(record, felt, got, t),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 10, 24, 0),
          child: Text(
            gap > .08
                ? 'You feel surer than you are'
                : gap < -.08
                ? 'You know more than you think'
                : 'You know what you know',
            style: type(
              28,
              book: true,
              weight: FontWeight.w600,
              height: 1.15,
              optical: true,
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 10, 24, 0),
          child: Text(
            'On average you said ${(felt * 100).round()}% sure, and you were right ${(got * record.length).round()} times out of ${record.length}. ${widget.verdict}',
            style: type(16, color: const Color(0xffc9c4c8), height: 1.4),
          ),
        ),
      ],
    );
  }
}

class _Dial extends CustomPainter {
  _Dial(this.sure, this.right, this.tint);
  final double sure;
  final bool? right;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    final c = Offset(size.width / 2, size.height - 22);
    final r = math.min(size.width / 2 - 34, size.height - 44);
    final share = (sure - .5) * 2;
    final color = switch (right) {
      true => const Color(0xff7ee2a0),
      false => const Color(0xffff8f6b),
      _ => Color.lerp(const Color(0xff7ab8ff), tint.glow, share)!,
    };
    const n = 41;
    for (var i = 0; i < n; i++) {
      final u = i / (n - 1);
      final a = math.pi + u * math.pi;
      final on = u <= share + .001;
      final swell = math.max(0, 1 - (u - share).abs() * 9);
      final inner = c + Offset(math.cos(a), math.sin(a)) * (r - 20 - swell * 9);
      final outer = c + Offset(math.cos(a), math.sin(a)) * (r + swell * 10);
      canvas.drawLine(
        inner,
        outer,
        Paint()
          ..strokeCap = StrokeCap.round
          ..strokeWidth = 4 + swell * 2.5
          ..color = on ? color : const Color(0x33ffffff),
      );
    }
    final a = math.pi + share * math.pi;
    final tip = c + Offset(math.cos(a), math.sin(a)) * (r - 2);
    canvas.drawCircle(tip, 15, glowPaint(color, 13, .8));
    canvas.drawCircle(c, r * .62, glowPaint(color, 40, .16 + share * .22));
    drawWords(
      canvas,
      '${(sure * 100).round()}%',
      c - const Offset(0, 62),
      type(58, weight: FontWeight.w700, tracking: -2.4, height: 1),
    );
    drawWords(
      canvas,
      sure < .56
          ? 'A coin toss'
          : sure < .75
          ? 'Leaning that way'
          : sure < .95
          ? 'Pretty sure'
          : 'I’d bet on it',
      c - const Offset(0, 18),
      type(17, color: const Color(0xffd5d0d4)),
    );
  }

  @override
  bool shouldRepaint(_Dial old) => old.sure != sure || old.right != right;
}

class _Bridge extends CustomPainter {
  _Bridge(this.record, this.felt, this.got, this.t);
  final List<(double, bool)> record;
  final double felt, got, t;
  @override
  void paint(Canvas canvas, Size size) {
    final low = size.height - 44, top = 40.0;
    double y(double v) => low - (low - top) * v;
    final a = Offset(size.width * .3, y(felt * t));
    final b = Offset(size.width * .7, y(got * t));
    for (final (p, color, name, value) in [
      (a, const Color(0xffffb27a), 'How sure you felt', felt),
      (b, const Color(0xff7ee2a0), 'How often you were right', got),
    ]) {
      final column = Rect.fromLTRB(p.dx - 5, p.dy, p.dx + 5, low);
      canvas.drawRRect(
        RRect.fromRectAndRadius(column, const Radius.circular(5)),
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [color, color.withValues(alpha: 0)],
          ).createShader(column),
      );
      canvas.drawCircle(p, 44, glowPaint(color, 26, .55));
      canvas.drawCircle(p, 34, Paint()..color = color);
      drawWords(
        canvas,
        '${(value * t * 100).round()}',
        p,
        type(
          25,
          weight: FontWeight.w700,
          color: const Color(0xff1b120c),
          height: 1,
        ),
      );
      drawWords(
        canvas,
        name,
        Offset(p.dx, low + 22),
        type(14, color: const Color(0xffcac5c9)),
        width: 140,
      );
    }
    canvas.drawLine(
      a,
      b,
      Paint()
        ..strokeWidth = 2
        ..color = Color.fromRGBO(255, 255, 255, .4 * t),
    );
    for (final (i, r) in record.indexed) {
      final p = Offset.lerp(a, b, (i + 1) / (record.length + 1))!;
      canvas.drawCircle(
        p,
        7 * t,
        Paint()
          ..color = r.$2 ? const Color(0xff7ee2a0) : const Color(0xffff8f6b),
      );
    }
  }

  @override
  bool shouldRepaint(_Bridge old) => old.t != t;
}
