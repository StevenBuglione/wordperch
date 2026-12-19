import 'package:flutter/material.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listening_dock.dart';

class MiniPlayer extends StatelessWidget {
  const MiniPlayer(
    this.session,
    this.item,
    this.expand, {
    super.key,
    this.compact = false,
  });
  final LibrarySession session;
  final ListeningItem item;
  final VoidCallback expand;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final p = item.player;
    final tv = d.couch;
    final height = tv
        ? 84.0
        : d.mobile
        ? 50.0
        : 62.0;
    final actionSize = tv ? 68.0 : 48.0;
    final cover = Hero(
      tag: ('listening', item.book.id),
      child: BookCover(session, item.book, height - 14),
    );
    return GestureDetector(
      onVerticalDragEnd: (event) {
        if ((event.primaryVelocity ?? 0) < -180) expand();
      },
      child: GlassSurface(
        child: SizedBox(
          height: height,
          child: ListenableBuilder(
            listenable: p,
            builder: (context, _) {
              final running = p.playing || p.remaining > 0;
              return Padding(
                padding: EdgeInsets.symmetric(horizontal: tv ? 12 : 5),
                child: Row(
                  children: [
                    Expanded(
                      child: Press(
                        w.libraryContinueListening,
                        expand,
                        Padding(
                          padding: EdgeInsets.only(left: tv ? 12 : 8),
                          child: Row(
                            spacing: tv ? 20 : 10,
                            children: [
                              cover,
                              Expanded(
                                child: Column(
                                  mainAxisAlignment: MainAxisAlignment.center,
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Flexible(
                                      child: text(
                                        item.book.title,
                                        tv ? 23 : 15,
                                        bold: true,
                                        lines: 1,
                                        tracking: -.3,
                                      ),
                                    ),
                                    if (MediaQuery.textScalerOf(
                                          context,
                                        ).scale(1) <
                                        1.35)
                                      Flexible(
                                        child: text(
                                          w.libraryChapter(p.r.section + 1),
                                          tv ? 19 : 13,
                                          lines: 1,
                                          color: muted,
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                        first: tv,
                        grow: false,
                      ),
                    ),
                    circle(
                      running ? w.readerPlaybackPause : w.settingsPlay,
                      running ? Icons.pause_rounded : Icons.play_arrow_rounded,
                      p.toggle,
                      flat: true,
                      size: actionSize,
                    ),
                    if (!compact)
                      circle(
                        w.clientNextSentence,
                        Icons.skip_next_rounded,
                        () => p.skip(1),
                        flat: true,
                        size: actionSize,
                      ),
                  ],
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}
