import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../corners/icons.dart';
import '../../i18n/language.dart';

String pauseClock(Duration time) {
  final seconds = time.inSeconds;
  final minutes = '${seconds ~/ 60 % 60}', rest = '${seconds % 60}';
  final hours = seconds ~/ 3600;
  return [
    if (hours > 0) '$hours',
    if (hours > 0) minutes.padLeft(2, '0') else minutes,
    rest.padLeft(2, '0'),
  ].join(':');
}

class PauseLine extends StatelessWidget {
  const PauseLine({
    required this.place,
    required this.at,
    required this.gone,
    required this.left,
    required this.lit,
    super.key,
  });
  final double place, at;
  final Duration gone, left;
  final bool lit;

  static const tall = 78.0;
  static const _bar = 11.0, _middle = 16.0;

  @override
  Widget build(BuildContext context) {
    final stepping = (at - place).abs() > .0001;
    return SizedBox(
      height: tall,
      child: LayoutBuilder(
        builder: (context, box) => TweenAnimationBuilder<double>(
          tween: Tween(end: lit ? 1 : 0),
          duration: motion(context, 180),
          builder: (context, strength, _) => TweenAnimationBuilder<double>(
            tween: Tween(end: at.clamp(0.0, 1.0)),
            duration: motion(context, 240),
            curve: Curves.easeOutCubic,
            builder: (context, now, _) => Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned.fill(
                  child: CustomPaint(
                    painter: _Bar(
                      now,
                      stepping ? place : now,
                      strength,
                      stepping: stepping,
                    ),
                  ),
                ),
                _under(context, now * box.maxWidth, box.maxWidth, stepping),
                Positioned(
                  right: 0,
                  top: 40,
                  child: text(
                    context.words.tvPauseTimeLeft(pauseClock(left)),
                    26,
                    weight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _under(BuildContext context, double x, double width, bool stepping) {
    const half = 70.0;
    return Positioned(
      left: x.clamp(half, width - half) - half,
      top: 40,
      width: 2 * half,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Align(
            alignment: Alignment(((x - half) / half).clamp(-1, 0), 0),
            child: text(
              pauseClock(gone),
              26,
              weight: FontWeight.w600,
              lines: 1,
            ),
          ),
          if (!stepping)
            Positioned(
              left: x < half ? half + 14 : 2 * half - 24,
              top: 1,
              child: const _Paused(),
            ),
        ],
      ),
    );
  }
}

class _Paused extends StatelessWidget {
  const _Paused();

  @override
  Widget build(BuildContext context) => Container(
    width: 32,
    height: 32,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      border: Border.all(color: Tones.of(context).ink, width: 2.5),
    ),
    child: WpGlyph(CornerIcons.pauses, size: 18, color: Tones.of(context).ink),
  );
}

class _Bar extends CustomPainter {
  const _Bar(this.at, this.place, this.lit, {required this.stepping});
  final double at, place, lit;
  final bool stepping;

  @override
  void paint(Canvas canvas, Size size) {
    final tall = PauseLine._bar + 5 * lit;
    final track = RRect.fromRectAndRadius(
      Rect.fromLTWH(0, PauseLine._middle - tall / 2, size.width, tall),
      Radius.circular(tall / 2),
    );
    final x = size.width * at, spot = size.width * place;
    canvas
      ..save()
      ..clipRRect(track)
      ..drawRRect(
        track,
        Paint()..color = Colors.white.withValues(alpha: .2 + .06 * lit),
      )
      ..drawRect(
        Rect.fromLTRB(0, track.top, x, track.bottom),
        Paint()..color = Colors.white.withValues(alpha: .62 + .34 * lit),
      )
      ..drawRRect(
        track.deflate(.75),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5
          ..color = Colors.white.withValues(alpha: .16 + .12 * lit),
      )
      ..restore();
    void mark(double x, Color color, double reach) {
      final head = RRect.fromRectAndRadius(
        Rect.fromCenter(
          center: Offset(x.clamp(4, size.width - 4), PauseLine._middle),
          width: 8,
          height: tall + reach,
        ),
        const Radius.circular(4),
      );
      canvas
        ..drawRRect(
          head.inflate(3),
          Paint()..color = Colors.black.withValues(alpha: .34),
        )
        ..drawRRect(head, Paint()..color = color);
    }

    if (stepping) mark(spot, gold, 0);
    mark(x, stepping ? Colors.white : gold, 12 + 6 * lit);
  }

  @override
  bool shouldRepaint(_Bar old) =>
      old.at != at ||
      old.place != place ||
      old.lit != lit ||
      old.stepping != stepping;
}
