import 'package:flutter/material.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import 'listen_controller.dart';

/// Center the spoken line. Nearby sentences stay quiet and word styling does
/// not change the measured line height.
class ListenPassage extends StatelessWidget {
  const ListenPassage(this.player, this.couch, {super.key});
  final ListenController player;
  final bool couch;

  @override
  Widget build(BuildContext context) {
    final track = player.track;
    if (track.sentences.isEmpty) return const SizedBox.shrink();
    final index = track
        .sentence(player.r.offset)
        .clamp(0, track.sentences.length - 1);
    final word = player.r.look.enabled('follow') ? player.highlight : null;
    final textAlign = couch ? TextAlign.center : TextAlign.start;
    final base = type(couch ? 38 : 24, book: true, height: 1.52);
    final range = track.sentences[index];
    TextSpan line(ReadRange r, bool current) {
      if (!current ||
          word == null ||
          word.start < r.start ||
          word.end > r.end) {
        return TextSpan(
          text: track.text.substring(r.start, r.end),
          style: current
              ? base
              : base.copyWith(color: white.withValues(alpha: .32)),
        );
      }
      return TextSpan(
        style: base,
        children: [
          TextSpan(text: track.text.substring(r.start, word.start)),
          TextSpan(
            text: track.text.substring(word.start, word.end),
            style: const TextStyle(
              color: gold,
              decoration: TextDecoration.underline,
            ),
          ),
          TextSpan(text: track.text.substring(word.end, r.end)),
        ],
      );
    }

    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: couch ? 1020 : 700),
        child: LayoutBuilder(
          builder: (c, box) {
            if (box.maxHeight <= 0) return const SizedBox.shrink();
            final span = line(range, true);
            final painter = TextPainter(
              text: span,
              textDirection: TextDirection.ltr,
              textAlign: textAlign,
              textScaler: MediaQuery.textScalerOf(c),
            )..layout(maxWidth: box.maxWidth);
            final relative = ((word?.start ?? player.r.offset) - range.start)
                .clamp(0, range.end - range.start);
            final pos = painter.getOffsetForCaret(
              TextPosition(offset: relative),
              Rect.zero,
            );
            final top =
                box.maxHeight * .44 - pos.dy - painter.preferredLineHeight / 2;
            final bottom = top + painter.height;
            painter.dispose();
            return ClipRect(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (index > 0)
                    Positioned(
                      bottom: box.maxHeight - top + 18,
                      left: 0,
                      right: 0,
                      child: ExcludeSemantics(
                        child: Text.rich(
                          line(track.sentences[index - 1], false),
                          textAlign: textAlign,
                        ),
                      ),
                    ),
                  Positioned(
                    top: top,
                    left: 0,
                    right: 0,
                    child: Text.rich(span, textAlign: textAlign),
                  ),
                  if (index + 1 < track.sentences.length)
                    Positioned(
                      top: bottom + 18,
                      left: 0,
                      right: 0,
                      child: ExcludeSemantics(
                        child: Text.rich(
                          line(track.sentences[index + 1], false),
                          textAlign: textAlign,
                        ),
                      ),
                    ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}
