import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'narration.dart';

class PhoneMoment extends StatefulWidget {
  const PhoneMoment(this.playback, this.playLabel, this.paragraph, {super.key});
  final StudyNarration playback;
  final String playLabel;
  final Widget paragraph;

  @override
  State<PhoneMoment> createState() => _PhoneMomentState();
}

class _PhoneMomentState extends State<PhoneMoment> {
  StudyNarration get audio => widget.playback;
  double travel = 0;
  bool dragging = false;
  late int from;
  @override
  void initState() {
    super.initState();
    from = audio.cursor;
  }

  @override
  void didUpdateWidget(PhoneMoment oldWidget) {
    super.didUpdateWidget(oldWidget);
    final at = audio.cursor;
    if (at != from) {
      direction = (at - from).sign;
      from = at;
    }
  }

  int direction = 1;
  void cancel() => setState(() {
    travel = 0;
    dragging = false;
  });
  void finish(DragEndDetails end) {
    if (!dragging) return;
    final v = end.primaryVelocity ?? 0;
    final delta = v.abs() > 540
        ? v
        : travel.abs() > 60
        ? travel
        : 0;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    cancel();
    if (delta != 0) {
      audio.move(
        audio.cursor + (rtl ? delta.sign.toInt() : -delta.sign.toInt()),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tone = Tones.of(context);
    final at = audio.cursor;
    final count = audio.lines.length;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final reduced = MediaQuery.disableAnimationsOf(context);
    final edge =
        (at == 0 && (travel > 0) != rtl) ||
        (at == count - 1 && (travel < 0) != rtl);
    final shift = reduced
        ? 0.0
        : travel.clamp(-110.0, 110.0) * (edge ? .14 : .58);
    Widget skip(String label, IconData icon, int target) => IconButton(
      tooltip: label,
      onPressed: target >= 0 && target < count
          ? () => audio.move(target)
          : null,
      icon: WpGlyph(
        icon,
        size: 25,
        color: target >= 0 && target < count
            ? tone.ink
            : tone.ink.withValues(alpha: .28),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (count > 1)
          Semantics(
            label: w.studyMomentNOfM(at + 1, count),
            child: Row(
              children: [
                for (var i = 0; i < count; i++) ...[
                  if (i > 0) gap(math.min(5, 80 / count).toDouble()),
                  Expanded(
                    child: AnimatedContainer(
                      duration: motion(context, 200),
                      height: 3.5,
                      decoration: pane(
                        fill: i <= at
                            ? tone.ink
                            : tone.ink.withValues(alpha: .2),
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        Listener(
          onPointerCancel: (_) {
            if (dragging) cancel();
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onHorizontalDragStart: count == 1
                ? null
                : (_) => setState(() {
                    dragging = true;
                    travel = 0;
                  }),
            onHorizontalDragUpdate: count == 1
                ? null
                : (e) => setState(() => travel += e.delta.dx),
            onHorizontalDragCancel: count == 1 ? null : cancel,
            onHorizontalDragEnd: count == 1 ? null : finish,
            child: ClipRect(
              child: AnimatedContainer(
                transform: Matrix4.translationValues(shift, 0, 0),
                duration: dragging ? Duration.zero : motion(context, 220),
                curve: Curves.easeOutCubic,
                constraints: BoxConstraints(
                  minHeight: displayOf(context).short ? 74 : 152,
                ),
                alignment: AlignmentDirectional.centerStart,
                padding: EdgeInsets.symmetric(
                  vertical: displayOf(context).short ? 7 : 20,
                ),
                child: TweenAnimationBuilder<double>(
                  key: ValueKey(at),
                  tween: Tween(begin: 0, end: 1),
                  duration: motion(context, 275),
                  curve: Curves.easeOutCubic,
                  child: widget.paragraph,
                  builder: (_, v, child) => Transform.translate(
                    offset: Offset(
                      (rtl ? -1 : 1) * direction * 34 * (1 - v),
                      0,
                    ),
                    child: child,
                  ),
                ),
              ),
            ),
          ),
        ),
        Row(
          children: [
            Expanded(
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: text(
                  '${at + 1} / $count',
                  14,
                  color: tone.secondary,
                  lines: 1,
                ),
              ),
            ),
            if (count > 1)
              skip(w.studyPreviousMoment, Icons.skip_previous_rounded, at - 1),
            gap(6),
            circle(
              widget.playLabel,
              audio.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
              audio.toggle,
              primary: true,
              size: 54,
            ),
            gap(6),
            if (count > 1)
              skip(w.studyNextMoment, Icons.skip_next_rounded, at + 1),
            Expanded(
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: action(
                  audio.rate == 1 ? '1×' : '${audio.rate}×',
                  null,
                  audio.cycle,
                  flat: true,
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }
}
