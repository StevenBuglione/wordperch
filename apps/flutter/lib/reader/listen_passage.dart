import 'package:material_ui/material_ui.dart';

import '../domain/text_anchor.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import 'listen_controller.dart';

class ListenPassage extends StatelessWidget {
  const ListenPassage(this.player, this.couch, {this.preview, super.key});
  final ListenController player;
  final bool couch;
  final double? preview;
  static const _beside = .32, _spokenOnLight = Color(0xff784d00);

  @override
  Widget build(BuildContext context) {
    final track = player.track;
    if (track.sentences.isEmpty) return const SizedBox.shrink();
    final offset = preview == null ? player.r.offset : track.target(preview!);
    final index = track.sentence(offset).clamp(0, track.sentences.length - 1);
    final word = preview != null && track.words.isNotEmpty
        ? track.words[track.word(offset)]
        : player.r.look.enabled('follow')
        ? player.highlight
        : null;
    final textAlign = couch ? TextAlign.center : TextAlign.start;
    final range = track.sentences[index];
    final length = range.end - range.start;
    final tones = Tones.of(context);
    final base = type(
      couch
          ? (length > 360
                ? 36
                : length > 190
                ? 46
                : 58)
          : onPhone(context, 22, 24),
      book: true,
      height: couch ? 1.35 : 1.52,
    ).copyWith(color: tones.ink);
    TextSpan line(ReadRange r, bool current) {
      if (!current ||
          word == null ||
          word.start < r.start ||
          word.end > r.end) {
        return TextSpan(
          text: track.text.substring(r.start, r.end),
          style: current
              ? base
              : base.copyWith(color: tones.ink.withValues(alpha: _beside)),
        );
      }
      return TextSpan(
        style: base,
        children: [
          TextSpan(text: track.text.substring(r.start, word.start)),
          TextSpan(
            text: track.text.substring(word.start, word.end),
            style: TextStyle(
              color: tones.isDark ? gold : _spokenOnLight,
              decoration: TextDecoration.underline,
              decorationColor: tones.ink,
            ),
          ),
          TextSpan(text: track.text.substring(word.end, r.end)),
        ],
      );
    }

    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: couch ? 1440 : 700),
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
            final relative = ((word?.start ?? offset) - range.start).clamp(
              0,
              range.end - range.start,
            );
            final pos = painter.getOffsetForCaret(
              TextPosition(offset: relative),
              Rect.zero,
            );
            final top = couch && painter.height <= box.maxHeight
                ? (box.maxHeight - painter.height) / 2
                : box.maxHeight * (couch ? .5 : .44) -
                      pos.dy -
                      painter.preferredLineHeight / 2;
            final bottom = top + painter.height;
            painter.dispose();
            return ClipRect(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (!couch && index > 0)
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
                  if (!couch && index + 1 < track.sentences.length)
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
