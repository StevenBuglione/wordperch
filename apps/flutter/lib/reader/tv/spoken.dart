import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../listen_controller.dart';

class TvSpoken extends StatelessWidget {
  const TvSpoken(this.player, {super.key});
  final ListenController player;

  static const waiting = .6, _near = 48.0, _between = 38.0, _middle = .53;

  static double size(int letters) => switch (letters) {
    <= 56 => 104,
    <= 90 => 88,
    <= 170 => 72,
    <= 280 => 60,
    <= 420 => 50,
    _ => 42,
  };

  @override
  Widget build(BuildContext context) {
    final track = player.track;
    if (track.sentences.isEmpty) return const SizedBox.shrink();
    final offset = player.r.offset, last = track.sentences.length - 1;
    final index = track.sentence(offset).clamp(0, last);
    final now = track.sentences[index];
    final word = player.r.look.enabled('follow') && player.marksWords
        ? player.highlight
        : null;
    final ink = Tones.of(context).ink;
    final rest = ink.withValues(alpha: waiting);
    final main = type(
      size(now.end - now.start),
      book: true,
      weight: FontWeight.w500,
      height: 1.2,
      tracking: -.8,
    ).copyWith(color: ink);
    final beside = type(_near, book: true, height: 1.3).copyWith(color: rest);
    final inside =
        word != null && word.start >= now.start && word.end <= now.end;
    final spoken = inside ? word.end : now.end;
    final span = TextSpan(
      style: main,
      children: [
        TextSpan(text: track.text.substring(now.start, spoken)),
        TextSpan(
          text: track.text.substring(spoken, now.end),
          style: TextStyle(color: rest),
        ),
      ],
    );
    Widget other(ReadRange range, {int? lines}) => ExcludeSemantics(
      child: Text(
        track.text.substring(range.start, range.end).trim(),
        style: beside,
        maxLines: lines,
        overflow: lines == null ? null : TextOverflow.ellipsis,
      ),
    );
    return LayoutBuilder(
      builder: (context, box) {
        if (box.maxHeight <= 0) return const SizedBox.shrink();
        final painter = TextPainter(
          text: span,
          textDirection: TextDirection.ltr,
          textScaler: MediaQuery.textScalerOf(context),
        )..layout(maxWidth: box.maxWidth);
        final height = painter.height;
        final caret = painter.getOffsetForCaret(
          TextPosition(offset: (spoken - now.start - 1).clamp(0, 1 << 30)),
          Rect.zero,
        );
        painter.dispose();
        final room = box.maxHeight * .72;
        final top = height <= room
            ? math.min(
                box.maxHeight * _middle - height / 2,
                box.maxHeight - height,
              )
            : (box.maxHeight * _middle - caret.dy).clamp(
                box.maxHeight * .9 - height,
                box.maxHeight * .1,
              );
        return _Edge(
          height > room,
          child: _Arriving(
            key: ValueKey((player.r.href, index)),
            child: Stack(
              fit: StackFit.expand,
              children: [
                if (index > 0)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: box.maxHeight - top + _between,
                    child: other(track.sentences[index - 1]),
                  ),
                Positioned(left: 0, right: 0, top: top, child: Text.rich(span)),
                if (index < last)
                  Positioned(
                    left: 0,
                    right: 0,
                    top: top + height + _between,
                    child: other(track.sentences[index + 1], lines: 2),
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
