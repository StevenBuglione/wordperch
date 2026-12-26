import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../corners/icons.dart';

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
    this.mark = gold,
    this.paused = true,
    super.key,
  });
  final bool paused;
  final double place, at;
  final String gone, left;
  final bool lit;
  final Color mark;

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
                      mark,
                      stepping: stepping,
                    ),
                  ),
                ),
                Positioned(
                  left: 0,
                  right: 0,
                  top: 40,
                  bottom: 0,
                  child: CustomMultiChildLayout(
                    delegate: _Times(now),
                    children: [
                      LayoutId(
                        id: _Time.left,
                        child: text(left, 26, weight: FontWeight.w600),
                      ),
                      LayoutId(
                        id: _Time.gone,
                        child: text(
                          gone,
                          26,
                          weight: FontWeight.w600,
                          lines: 1,
                        ),
                      ),
                      if (paused && !stepping)
                        LayoutId(id: _Time.paused, child: const _Paused()),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

enum _Time { gone, paused, left }

class _Times extends MultiChildLayoutDelegate {
  _Times(this.at);
  final double at;

  static const _gap = 12.0, _apart = 28.0;

  @override
  void performLayout(Size size) {
    final room = BoxConstraints.loose(Size(size.width, double.infinity));
    final left = layoutChild(_Time.left, room);
    final gone = layoutChild(_Time.gone, room);
    final paused = hasChild(_Time.paused)
        ? layoutChild(_Time.paused, room)
        : null;
    final sign = gone.width == 0 ? 0.0 : _gap;
    final wide = gone.width + (paused == null ? 0 : sign + paused.width);
    final end = size.width - (left.width == 0 ? 0 : left.width + _apart);
    final most = end > wide ? end - wide : 0.0;
    final start = (at * size.width - gone.width / 2).clamp(0.0, most);
    positionChild(_Time.left, Offset(size.width - left.width, 0));
    positionChild(_Time.gone, Offset(start, 0));
    if (paused != null) {
      positionChild(
        _Time.paused,
        Offset(
          start + gone.width + sign,
          gone.width == 0 ? 1 : (gone.height - paused.height) / 2,
        ),
      );
    }
  }

  @override
  bool shouldRelayout(_Times old) => old.at != at;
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
  const _Bar(this.at, this.place, this.lit, this.own, {required this.stepping});
  final double at, place, lit;
  final Color own;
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

    if (stepping) mark(spot, own, 0);
    mark(x, stepping ? Colors.white : own, 12 + 6 * lit);
  }

  @override
  bool shouldRepaint(_Bar old) =>
      old.at != at ||
      old.place != place ||
      old.lit != lit ||
      old.own != own ||
      old.stepping != stepping;
}
