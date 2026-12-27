import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/music.dart';
import '../i18n/language.dart';
import '../music/cover.dart';
import '../music/dock.dart';
import '../music/mark.dart';
import '../music/reading_music.dart';
import 'sound_capsule.dart';

class MusicCapsule extends StatelessWidget {
  const MusicCapsule(this.music, {super.key});
  final ReadingMusic music;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: music,
    builder: (context, _) {
      final words = context.words, runs = music.playing;
      return SoundCapsule(
        label: words.musicTitle,
        open: () => unawaited(
          showMusicCard(context, music, origin: AlignmentDirectional.topEnd),
        ),
        picture: switch (music.due) {
          final due? when plays(due) => MusicCover.of(music.desk, due, 30),
          _ => const SizedBox.square(
            dimension: 30,
            child: Center(child: MarkGlyph(Mark.noNote)),
          ),
        },
        runs: runs,
        press: runs ? words.musicPause : words.musicPlay,
        turn: music.toggle,
      );
    },
  );
}
