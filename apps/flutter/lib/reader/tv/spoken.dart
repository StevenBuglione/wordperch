import 'package:material_ui/material_ui.dart';

import '../../domain/text_anchor.dart';
import '../listen_controller.dart';
import 'said.dart';

class TvSpoken extends StatelessWidget {
  const TvSpoken(this.player, {super.key});
  final ListenController player;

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
    final inside =
        word != null && word.start >= now.start && word.end <= now.end;
    String said(ReadRange range) =>
        track.text.substring(range.start, range.end);
    return TvSaid(
      (player.r.href, index),
      said(now),
      spoken: inside ? word.end - now.start : null,
      before: index > 0
          ? TvSaid.near(context, said(track.sentences[index - 1]))
          : null,
      after: index < last
          ? TvSaid.near(context, said(track.sentences[index + 1]), lines: 2)
          : null,
    );
  }
}
