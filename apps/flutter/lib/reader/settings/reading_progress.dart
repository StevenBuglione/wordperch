import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/activity.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

class ReadingProgress extends StatelessWidget {
  const ReadingProgress(this.stats, this.edit, {super.key});

  final ReadingActivity stats;
  final VoidCallback? edit;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final minutes = stats.goals['minutesPerDay'] as int?;
    final books = stats.goals['booksPerYear'] as int?;
    final finished = stats.periods['year']!['booksFinished'] ?? 0;
    final target = minutes != null && minutes > 0;
    final short = displayOf(context).short;
    final diameter = short ? 264.0 : 314.0;
    final accent = tone.accent;
    final label = context.words.libraryInboxToday;
    final large = MediaQuery.textScalerOf(context).scale(20) > 25;
    final today = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!short) gap(12),
        Stack(
          alignment: Alignment.topCenter,
          children: [
            if (target)
              ConstrainedBox(
                constraints: BoxConstraints(maxWidth: diameter),
                child: AspectRatio(
                  aspectRatio: 2,
                  child: TweenAnimationBuilder<double>(
                    tween: Tween(
                      begin: 0,
                      end: (stats.minutes / minutes).clamp(0.0, 1.0),
                    ),
                    duration: motion(context, 680),
                    curve: Curves.easeOutCubic,
                    builder: (_, progress, child) => CustomPaint(
                      painter: _DailyArc(progress, accent, tone.control),
                    ),
                  ),
                ),
              ),
            Column(
              children: [
                if (target)
                  gap(
                    large
                        ? diameter / 2
                        : short
                        ? 34
                        : 46,
                  ),
                text(
                  label,
                  26,
                  label: true,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                  heading: true,
                ),
                gap(6),
                if (target && !large)
                  _MinuteMeasure(stats.minutes, minutes, accent, short)
                else ...[
                  text(
                    context.words.libraryMinutesShort(stats.minutes),
                    short ? 39 : 46,
                    label: true,
                    height: 1.12,
                    align: TextAlign.center,
                  ),
                  if (target)
                    text(
                      context.words.settingsMinutesGoal(minutes),
                      18,
                      color: muted,
                      align: TextAlign.center,
                      phone: PhoneText.body,
                    ),
                ],
              ],
            ),
          ],
        ),
        if (edit != null) ...[
          gap(8),
          TextButton(
            onPressed: edit,
            style: TextButton.styleFrom(splashFactory: NoSplash.splashFactory),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: text(
                    context.words.clientReadingGoals,
                    19,
                    tracking: -.24,
                    align: TextAlign.center,
                    phone: PhoneText.body,
                  ),
                ),
                const SizedBox(width: 4),
                WpGlyph(
                  Icons.arrow_forward_ios_rounded,
                  size: 16,
                  color: tone.secondary,
                ),
              ],
            ),
          ),
        ],
      ],
    );
    final recent = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        _Fortnight(stats, accent),
        gap(12),
        text(
          context.words.settingsFortnight(stats.streak),
          17,
          tracking: -.22,
          color: muted,
          align: TextAlign.center,
        ),
        if (books != null) ...[
          gap(10),
          text(
            context.words.settingsGoalBooksLine(finished, books),
            19,
            tracking: -.25,
            align: TextAlign.center,
            phone: PhoneText.body,
          ),
        ],
      ],
    );
    return Padding(
      padding: EdgeInsets.only(bottom: short ? 20 : 34),
      child: short && !large && displayOf(context).w >= 700
          ? Row(
              children: [
                Expanded(child: today),
                const SizedBox(width: 24),
                Expanded(child: recent),
              ],
            )
          : Column(children: [today, gap(18), recent]),
    );
  }
}

class _MinuteMeasure extends StatelessWidget {
  const _MinuteMeasure(this.value, this.goal, this.accent, this.short);
  final int value, goal;
  final Color accent;
  final bool short;
  @override
  Widget build(BuildContext context) {
    final reached = value >= goal;
    final diameter = short ? 54.0 : 62.0;
    final number = text(
      '$value',
      short ? 57 : 65,
      label: true,
      tracking: -1.1,
      height: 1,
      align: TextAlign.center,
    );
    return Semantics(
      label: context.words.settingsMinutesOfGoal(value, goal),
      excludeSemantics: true,
      child: Column(
        children: [
          SizedBox(
            height: diameter + 6,
            child: Center(
              child: !reached
                  ? number
                  : TweenAnimationBuilder<double>(
                      tween: Tween(begin: 0, end: 1),
                      duration: motion(context, 1280),
                      builder: (c, t, _) =>
                          _Completion(t, diameter, accent, number),
                    ),
            ),
          ),
          text(
            reached
                ? context.words.libraryMinutesShort(value)
                : context.words.settingsMinutesGoal(goal),
            20,
            tracking: -.27,
            align: TextAlign.center,
          ),
        ],
      ),
    );
  }
}

class _Completion extends StatelessWidget {
  const _Completion(this.phase, this.size, this.accent, this.number);
  final double phase, size;
  final Color accent;
  final Widget number;

  @override
  Widget build(BuildContext context) {
    final grow = const Interval(
      .57,
      .78,
      curve: Curves.easeOutCubic,
    ).transform(phase);
    if (grow == 0) {
      return Transform.scale(
        scale: 1 - const Interval(.49, .57).transform(phase),
        child: number,
      );
    }
    final check = const Interval(
      .76,
      1,
      curve: Curves.easeInOut,
    ).transform(phase);
    final glyph = WpGlyph(
      Icons.check_rounded,
      size: size * .72,
      color: Tones.of(context) == Tones.contrast ? Colors.black : Colors.white,
    );
    return Transform.scale(
      scale: grow,
      child: Container(
        width: size,
        height: size,
        alignment: Alignment.center,
        decoration: BoxDecoration(shape: BoxShape.circle, color: accent),
        child: SizedBox.square(
          dimension: size * .72,
          child: Align(
            alignment: Alignment.centerLeft,
            child: ClipRect(
              child: Align(
                alignment: Alignment.centerLeft,
                widthFactor: check,
                child: glyph,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _DailyArc extends CustomPainter {
  const _DailyArc(this.progress, this.accent, this.track);
  final double progress;
  final Color accent, track;
  @override
  void paint(Canvas canvas, Size size) {
    final circle = Rect.fromCircle(
      center: size.bottomCenter(Offset.zero),
      radius: size.height - 4,
    );
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 8
      ..strokeCap = StrokeCap.round;
    canvas.drawArc(circle, math.pi, math.pi, false, line..color = track);
    if (progress > 0) {
      canvas.drawArc(
        circle,
        math.pi,
        math.pi * progress,
        false,
        line..color = accent,
      );
    }
  }

  @override
  bool shouldRepaint(_DailyArc old) =>
      old.progress != progress || old.accent != accent || old.track != track;
}

class _Fortnight extends StatelessWidget {
  const _Fortnight(this.stats, this.accent);
  final ReadingActivity stats;
  final Color accent;

  @override
  Widget build(BuildContext context) {
    final counts = {
      for (final item in stats.days) item['day']: item['minutes'] as int,
    };
    final local = MaterialLocalizations.of(context);
    final tone = Tones.of(context);
    final peak = counts.values.fold(1, math.max);
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 410),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          for (var i = 13; i >= 0; i--)
            Expanded(
              child: Builder(
                builder: (c) {
                  final day = stats.today - i, n = counts[day] ?? 0;
                  return Tooltip(
                    triggerMode: TooltipTriggerMode.tap,
                    message: c.words.settingsDayMinutes(
                      local.formatMediumDate(stats.day(day)),
                      n,
                    ),
                    child: Container(
                      height: 48,
                      alignment: Alignment.bottomCenter,
                      color: Colors.transparent,
                      padding: const EdgeInsets.symmetric(horizontal: 4),
                      child: Container(
                        height: 5 + 43 * n / peak,
                        decoration: BoxDecoration(
                          color: n == 0
                              ? tone.control
                              : i == 0
                              ? accent
                              : tone.secondary,
                          borderRadius: BorderRadius.circular(10),
                        ),
                      ),
                    ),
                  );
                },
              ),
            ),
        ],
      ),
    );
  }
}
