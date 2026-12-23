import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../i18n/language.dart';
import 'card.dart';
import 'cover.dart';
import 'mark.dart';
import 'player.dart';
import 'reading_music.dart';

Future<void> showMusicCard(
  BuildContext anchor,
  ReadingMusic music, {
  AlignmentDirectional origin = AlignmentDirectional.bottomCenter,
  Rect? around,
}) => showGlassPopover<void>(
  anchor,
  dismiss: anchor.words.commonClose,
  origin: origin,
  width: cardWidth,
  fallbackAnchor: around,
  builder: (_) => MusicCard(music),
);

class MusicButton extends StatelessWidget {
  const MusicButton(
    this.music, {
    this.origin = AlignmentDirectional.bottomCenter,
    this.around,
    this.side = 44,
    super.key,
  });
  final ReadingMusic music;
  final AlignmentDirectional origin;
  final GlobalKey? around;
  final double side;

  static Widget slot(
    ReadingMusic? music,
    Widget Function(BuildContext context, ReadingMusic? music) builder,
  ) => ListenableBuilder(
    listenable: Listenable.merge([?music]),
    builder: (context, _) => builder(
      context,
      music != null && music.offered && music.on ? music : null,
    ),
  );

  Rect? get _around {
    final box = around?.currentContext?.findRenderObject();
    return box is RenderBox && box.hasSize
        ? box.localToGlobal(Offset.zero) & box.size
        : null;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: music,
    builder: (context, _) {
      final due = music.due, still = !music.playing;
      final quiet =
          music.trouble == MusicTrouble.missing ||
          music.trouble == MusicTrouble.cannotPlay;
      return Semantics(
        value: music.player?.track?.title ?? due?.title,
        child: Press(
          context.words.musicTitle,
          () => unawaited(
            showMusicCard(context, music, origin: origin, around: _around),
          ),
          SizedBox.square(
            dimension: side,
            child: Center(
              child: plays(due) && !quiet
                  ? AnimatedContainer(
                      duration: motion(context, 200),
                      foregroundDecoration: pane(
                        radius: 7,
                        fill: Color(still ? 0x73000000 : 0),
                      ),
                      child: MusicCover.of(music.desk, due!, 30),
                    )
                  : const MarkGlyph(Mark.noNote),
            ),
          ),
        ),
      );
    },
  );
}
