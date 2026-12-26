import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cut_words.dart';

class TvSaid extends StatelessWidget {
  const TvSaid(
    this.id,
    this.now, {
    this.spoken,
    this.before,
    this.after,
    super.key,
  });
  final Object id;
  final String now;
  final int? spoken;
  final Widget? before, after;

  static const waiting = .6;
  static const _near = 48.0, _between = 38.0, _middle = .53;

  static double size(int letters) => switch (letters) {
    <= 56 => 104,
    <= 90 => 88,
    <= 170 => 72,
    <= 280 => 60,
    <= 420 => 50,
    _ => 42,
  };

  static Widget near(BuildContext context, String words, {int? lines}) {
    final style = type(
      _near,
      book: true,
      height: 1.3,
    ).copyWith(color: Tones.of(context).ink.withValues(alpha: waiting));
    return ExcludeSemantics(
      child: lines == null
          ? Text(words.trim(), style: style)
          : CutWords(words.trim(), style, lines: lines),
    );
  }

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final style = type(
      size(now.length),
      book: true,
      weight: FontWeight.w500,
      height: 1.2,
      tracking: -.8,
    ).copyWith(color: ink);
    return LayoutBuilder(
      builder: (context, box) {
        if (box.maxHeight <= 0) return const SizedBox.shrink();
        final now = this.spoken == null
            ? CutWords.on(context, this.now, style, room: box.maxWidth)
            : this.now;
        final spoken = this.spoken ?? now.length;
        final span = TextSpan(
          style: style,
          children: [
            TextSpan(text: now.substring(0, spoken)),
            TextSpan(
              text: now.substring(spoken),
              style: TextStyle(color: ink.withValues(alpha: waiting)),
            ),
          ],
        );
        final painter = TextPainter(
          text: span,
          textDirection: TextDirection.ltr,
          textScaler: MediaQuery.textScalerOf(context),
        )..layout(maxWidth: box.maxWidth);
        final height = painter.height;
        final caret = painter.getOffsetForCaret(
          TextPosition(offset: (spoken - 1).clamp(0, 1 << 30)),
          Rect.zero,
        );
        painter.dispose();
        final room = box.maxHeight * .72;
        final top = height <= room
            ? math.min(
                box.maxHeight * _middle - height / 2,
                box.maxHeight - height,
              )
            : math.max(
                math.min(box.maxHeight * .9 - height, box.maxHeight * .1),
                math.min(
                  box.maxHeight * _middle - caret.dy,
                  box.maxHeight * .1,
                ),
              );
        return _Edge(
          height > room,
          child: _Arriving(
            key: ValueKey(id),
            child: Stack(
              fit: StackFit.expand,
              children: [
                if (before case final before?)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: box.maxHeight - top + _between,
                    child: before,
                  ),
                Positioned(left: 0, right: 0, top: top, child: Text.rich(span)),
                if (after case final after?)
                  Positioned(
                    left: 0,
                    right: 0,
                    top: top + height + _between,
                    child: after,
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _Arriving extends StatelessWidget {
  const _Arriving({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 1, end: 0),
    duration: motion(context, 460),
    curve: Curves.easeOutCubic,
    child: RepaintBoundary(child: child),
    builder: (_, value, child) =>
        Transform.translate(offset: Offset(0, 54 * value), child: child),
  );
}

class _Edge extends StatelessWidget {
  const _Edge(this.soft, {required this.child});
  final bool soft;
  final Widget child;

  @override
  Widget build(BuildContext context) => soft
      ? ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (box) => const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              Color(0x00000000),
              Color(0xff000000),
              Color(0xff000000),
              Color(0x00000000),
            ],
            stops: [.03, .17, .8, 1],
          ).createShader(box),
          child: child,
        )
      : ClipRect(child: child);
}
