import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/phone_transport.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_cover.dart';
import '../listening_dock.dart';
import 'chips.dart';

class ListeningCapsule extends StatelessWidget {
  const ListeningCapsule(this.session, this.item, this.open, {super.key});
  final LibrarySession session;
  final ListeningItem item;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => GlassSurface(
    child: SizedBox(
      height: 46,
      child: ListenableBuilder(
        listenable: item.player,
        builder: (context, _) {
          final running = item.player.canPause;
          return Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Press(
                '${context.words.composerBackToBook}, ${item.book.title}',
                open,
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 12, end: 1),
                  child: SizedBox(
                    height: 46,
                    child: Center(
                      child: item.heard
                          ? HeardCover(session, item.book, const Size(30, 30))
                          : CoverThumb(session, item.book.id, 30),
                    ),
                  ),
                ),
                grow: false,
              ),
              SizedBox(
                width: 42,
                child: OverflowBox(
                  maxWidth: 48,
                  child: PhoneTransport(
                    running
                        ? context.words.composerPauseReading
                        : context.words.composerPlayReading,
                    running ? TransportMark.pause : TransportMark.play,
                    item.player.toggle,
                    mini: true,
                    size: 19,
                  ),
                ),
              ),
            ],
          );
        },
      ),
    ),
  );
}
