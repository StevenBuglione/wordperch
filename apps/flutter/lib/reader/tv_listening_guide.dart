import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';

class TvListeningGuide extends StatelessWidget {
  const TvListeningGuide(
    this.session,
    this.book,
    this.player,
    this.child, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tones = Tones.of(context);
    return Material(
      color: tones.canvas,
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): () =>
              Navigator.maybePop(context),
          const SingleActivator(LogicalKeyboardKey.mediaPlayPause):
              player.toggle,
          const SingleActivator(LogicalKeyboardKey.mediaFastForward): () =>
              player.skip(1),
          const SingleActivator(LogicalKeyboardKey.mediaRewind): () =>
              player.skip(-1),
        },
        child: BookLight(
          session,
          book,
          dim: .22,
          immersive: true,
          DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [tones.canvas.withValues(alpha: 0), tones.canvas],
                stops: const [.36, .72],
              ),
            ),
            child: SafeArea(
              child: Column(
                children: [
                  Expanded(
                    flex: 3,
                    child: Center(
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            BookCover(session, book, 255, lifted: true),
                            gap(20),
                            SizedBox(
                              width: 1120,
                              child: text(
                                book.title,
                                46,
                                book: true,
                                lines: 1,
                                align: TextAlign.center,
                              ),
                            ),
                            gap(20),
                            ListenableBuilder(
                              listenable: player,
                              builder: (c, _) => Row(
                                mainAxisSize: MainAxisSize.min,
                                spacing: 30,
                                children: [
                                  action(
                                    words.clientPreviousSentence,
                                    Icons.skip_previous_rounded,
                                    () => player.skip(-1),
                                    only: true,
                                    tv: true,
                                  ),
                                  action(
                                    player.playing
                                        ? words.readerPlaybackPause
                                        : words.settingsPlay,
                                    player.playing
                                        ? Icons.pause_rounded
                                        : Icons.play_arrow_rounded,
                                    player.toggle,
                                    only: true,
                                    tv: true,
                                    size: 94,
                                    primary: true,
                                  ),
                                  action(
                                    words.clientNextSentence,
                                    Icons.skip_next_rounded,
                                    () => player.skip(1),
                                    only: true,
                                    tv: true,
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  Expanded(
                    flex: 2,
                    child: SingleChildScrollView(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 24,
                        vertical: 16,
                      ),
                      child: child,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
