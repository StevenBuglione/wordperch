import 'package:material_ui/material_ui.dart';

import '../../domain/narration.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/glass_menu.dart';
import '../../ui/hand_speed.dart';
import '../../ui/menu_button.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'layout.dart';
import 'narration.dart';

String _label(ReaderStrings w, double rate) =>
    rate == 1 ? '1×' : w.figures('$rate×');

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
    final d = displayOf(context);
    final at = audio.cursor;
    final count = audio.lines.length;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final reduced = MediaQuery.disableAnimationsOf(context);
    final edge =
        (at == 0 && (travel > 0) != rtl) ||
        (at == count - 1 && (travel < 0) != rtl);
    final fourLines = 4 * 1.36 * MediaQuery.textScalerOf(context).scale(26);
    final shift = reduced
        ? 0.0
        : travel.clamp(-110.0, 110.0) * (edge ? .14 : .58);
    Widget skip(String label, IconData icon, int target) => IconButton(
      tooltip: label,
      style: IconButton.styleFrom(
        minimumSize: const Size.square(44),
        visualDensity: VisualDensity.standard,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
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
            child: StudyTrack(at + 1, count, tone.ink),
          ),
        Listener(
          onPointerCancel: (_) {
            if (dragging) cancel();
          },
          child: HandDetector(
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
                key: ValueKey(at),
                transform: Matrix4.translationValues(shift, 0, 0),
                duration: dragging ? Duration.zero : motion(context, 220),
                curve: Curves.easeOutCubic,
                constraints: BoxConstraints(
                  minHeight: d.short
                      ? 74
                      : d.mobile
                      ? 40 + fourLines
                      : 152,
                ),
                alignment: AlignmentDirectional.centerStart,
                padding: EdgeInsets.symmetric(vertical: d.short ? 7 : 20),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(begin: reduced ? 1 : 0, end: 1),
                  duration: motion(context, 210),
                  curve: Curves.easeOutCubic,
                  child: widget.paragraph,
                  builder: (_, v, child) => Opacity(
                    opacity: .5 + v * .5,
                    child: Transform.translate(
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
                  phone: PhoneText.note,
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
                child: GlassMenuButton<double>(
                  label: w.studyChangeSpeed,
                  origin: AlignmentDirectional.bottomEnd,
                  width: 144,
                  items: [
                    for (final speed in listenRates)
                      GlassMenuItem(
                        speed,
                        _label(context.words, speed),
                        null,
                        checked: speed == audio.rate,
                      ),
                  ],
                  choose: audio.setRate,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      minHeight: 44,
                      minWidth: 44,
                    ),
                    child: Center(
                      widthFactor: 1,
                      child: text(
                        _label(context.words, audio.rate),
                        16,
                        weight: FontWeight.w600,
                        phone: PhoneText.body,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }
}
