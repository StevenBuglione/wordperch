import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_cover.dart';
import '../listening_dock.dart';
import 'chips.dart';
import 'sound_capsule.dart';

class ListeningCapsule extends StatelessWidget {
  const ListeningCapsule(this.session, this.item, {super.key});
  final LibrarySession session;
  final ListeningItem item;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: item.player,
    builder: (context, _) {
      final runs = item.player.canPause;
      return SoundCapsule(
        label: '${context.words.composerBackToBook}, ${item.book.title}',
        open: () => session.openListening?.call(item),
        picture: item.heard
            ? HeardCover(session, item.book, const Size(30, 30))
            : CoverThumb(session, item.book.id, 30),
        runs: runs,
        press: runs
            ? context.words.composerPauseReading
            : context.words.composerPlayReading,
        turn: item.player.toggle,
      );
    },
  );
}
