import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'recap.dart';
import 'shell.dart';

class FinishPlan extends StatelessWidget {
  const FinishPlan({
    required this.minutes,
    required this.left,
    required this.today,
    required this.change,
    required this.started,
    required this.start,
    super.key,
  });
  final int minutes, left;
  final DateTime today;
  final bool started;
  final ValueChanged<int> change;
  final VoidCallback start;

  static const _days = [
    'Monday',
    'Tuesday',
    'Wednesday',
    'Thursday',
    'Friday',
    'Saturday',
    'Sunday',
  ];
  static const _months = [
    'January',
    'February',
    'March',
    'April',
    'May',
    'June',
    'July',
    'August',
    'September',
    'October',
    'November',
    'December',
  ];

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    final nights = (left / minutes).ceil();
    final end = today.add(Duration(days: nights - 1));
    return CardShell(
      title: 'You’d finish on',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ClipRect(
            child: AnimatedSwitcher(
              duration: motion(context, 260),
              transitionBuilder: (child, shown) => FadeTransition(
                opacity: shown,
                child: SlideTransition(
                  position: Tween(
                    begin: const Offset(0, .35),
                    end: Offset.zero,
                  ).animate(shown),
                  child: child,
                ),
              ),
              layoutBuilder: (current, previous) =>
                  Stack(children: [...previous, ?current]),
              child: Text(
                '${_days[end.weekday - 1]},\n${_months[end.month - 1]} ${end.day}',
                key: ValueKey(end),
                style: type(
                  43,
                  book: true,
                  weight: FontWeight.w500,
                  color: cardInk,
                  height: 1.02,
                  tracking: -1.2,
                  optical: true,
                ),
              ),
            ),
          ),
          const SizedBox(height: 20),
          SizedBox(
            height: 112,
            child: CustomPaint(painter: _Nights(nights, today.weekday, tint)),
          ),
          const SizedBox(height: 14),
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Text(
                '$minutes',
                style: type(
                  30,
                  weight: FontWeight.w700,
                  tracking: -1,
                  height: 1,
                ),
              ),
              const SizedBox(width: 6),
              Expanded(
                child: Text(
                  'minutes a night',
                  style: type(16, color: cardQuiet, height: 1.2),
                ),
              ),
              Text(
                '$nights ${nights == 1 ? 'night' : 'nights'}',
                style: type(16, color: cardQuiet, height: 1.2),
              ),
            ],
          ),
          const SizedBox(height: 10),
          _Minutes(minutes, change, tint),
          const SizedBox(height: 18),
          AnimatedSwitcher(
            duration: motion(context, 300),
            child: started
                ? SizedBox(
                    key: const ValueKey('on'),
                    height: 52,
                    child: Center(
                      child: Text(
                        'Reminder set for 9:30 each night',
                        style: type(
                          16.5,
                          weight: FontWeight.w600,
                          color: tint.glow,
                        ),
                      ),
                    ),
                  )
                : BigButton('Remind me each night', start),
          ),
        ],
      ),
    );
  }
}

class _Minutes extends StatelessWidget {
  const _Minutes(this.minutes, this.change, this.tint);
  final int minutes;
  final ValueChanged<int> change;
  final BookTint tint;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      void pick(double x) {
        final next = (5 + (x / box.maxWidth).clamp(0, 1) * 55).round() ~/ 5 * 5;
        final kept = next.clamp(5, 60);
        if (kept == minutes) return;
        Haptics.selection();
        change(kept);
      }

      return Semantics(
        slider: true,
        label: 'Minutes a night',
        value: '$minutes',
        onIncrease: () => change(math.min(60, minutes + 5)),
        onDecrease: () => change(math.max(5, minutes - 5)),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => pick(d.localPosition.dx),
          onHorizontalDragUpdate: (d) => pick(d.localPosition.dx),
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: (minutes - 5) / 55),
            duration: motion(context, 180),
            curve: curve,
            builder: (context, v, _) => CustomPaint(
              size: Size(box.maxWidth, 48),
              painter: _MinutesPainter(v, tint),
            ),
          ),
        ),
      );
    },
  );
}

class _MinutesPainter extends CustomPainter {
  _MinutesPainter(this.v, this.tint);
  final double v;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    final track = RRect.fromRectAndRadius(
      Rect.fromLTWH(0, 4, size.width, 40),
      const Radius.circular(20),
    );
    canvas.drawRRect(track, Paint()..color = const Color(0x1cffffff));
    canvas.save();
    canvas.clipRRect(track);
    final reach = 40 + (size.width - 40) * v;
    final fill = Rect.fromLTWH(0, 4, reach, 40);
    canvas.drawRRect(
      RRect.fromRectAndRadius(fill, const Radius.circular(20)),
      Paint()
        ..shader = LinearGradient(
          colors: [tint.accent, tint.glow],
        ).createShader(Rect.fromLTWH(0, 0, size.width, 40)),
    );
    canvas.restore();
    canvas.drawCircle(
      Offset(reach - 20, 24),
      16,
      Paint()
        ..color = const Color(0x66000000)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5),
    );
    canvas.drawCircle(
      Offset(reach - 20, 24),
      16,
      Paint()..color = Colors.white,
    );
  }

  @override
  bool shouldRepaint(_MinutesPainter old) => old.v != v;
}

class _Nights extends CustomPainter {
  _Nights(this.nights, this.first, this.tint);
  final int nights, first;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    const rows = 5;
    final columns = 14;
    final step = size.width / columns;
    for (var i = 0; i < rows * columns; i++) {
      final at = Offset(
        step * (i % columns) + step / 2,
        11 + (i ~/ columns) * 22.5,
      );
      final on = i < nights;
      final last = i == nights - 1;
      if (last) {
        canvas.drawCircle(
          at,
          13,
          Paint()
            ..color = tint.glow.withValues(alpha: .5)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 8),
        );
      }
      canvas.drawCircle(
        at,
        last
            ? 8
            : on
            ? 6.5
            : 2,
        Paint()
          ..color = last
              ? Colors.white
              : on
              ? Color.lerp(tint.accent, tint.glow, i / nights)!
              : const Color(0x2bffffff),
      );
    }
  }

  @override
  bool shouldRepaint(_Nights old) => old.nights != nights;
}
