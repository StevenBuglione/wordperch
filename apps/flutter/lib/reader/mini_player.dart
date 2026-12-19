import 'package:flutter/material.dart';

import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_options.dart';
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
                    if (!d.mobile && !d.narrow) ...[
                      circle(
                        w.clientPreviousSentence,
                        Icons.fast_rewind_rounded,
                        () => p.skip(-1),
                        flat: true,
                        size: actionSize,
                      ),
                      circle(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                        p.toggle,
                        flat: true,
                        size: actionSize,
                      ),
                      circle(
                        w.clientNextSentence,
                        Icons.fast_forward_rounded,
                        () => p.skip(1),
                        flat: true,
                        size: actionSize,
                      ),
                      gap(14),
                    ],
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
                                        tv
                                            ? 23
                                            : compact
                                            ? 16
                                            : 17,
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
                                          tv
                                              ? 19
                                              : compact
                                              ? 14
                                              : 15,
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
                    if (!d.mobile && !d.narrow)
                      action(
                        '${p.rate.toStringAsFixed(1)}×',
                        null,
                        () => listenSpeed(context, p),
                        flat: true,
                        tv: tv,
                      )
                    else
                      circle(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                        p.toggle,
                        flat: true,
                        size: actionSize,
                      ),
                    if (!compact && (d.mobile || d.narrow))
                      circle(
                        w.clientNextSentence,
                        Icons.fast_forward_rounded,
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
