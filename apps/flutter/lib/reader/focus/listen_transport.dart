import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../data/catalog.dart';
import '../../domain/narration.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../listen_options.dart';
import '../listen_passage.dart';
import 'menu.dart';

class ListenTransport {
  const ListenTransport(this.player, this.hidden, this.active);
  final ListenController player;
  final bool hidden;
  final ValueChanged<bool> active;

  bool handle(LogicalKeyboardKey key) {
    switch (key) {
      case LogicalKeyboardKey.mediaPlayPause:
      case LogicalKeyboardKey.space:
        player.toggle();
      case LogicalKeyboardKey.mediaTrackPrevious:
      case LogicalKeyboardKey.mediaRewind:
        player.skip(-1);
      case LogicalKeyboardKey.mediaTrackNext:
      case LogicalKeyboardKey.mediaFastForward:
        player.skip(1);
      case LogicalKeyboardKey.select:
      case LogicalKeyboardKey.enter:
      case LogicalKeyboardKey.numpadEnter:
        if (!hidden) return false;
        player.toggle();
      case LogicalKeyboardKey.arrowRight:
      case LogicalKeyboardKey.arrowLeft:
        if (!hidden) return false;
        player.skip(key == LogicalKeyboardKey.arrowLeft ? -1 : 1);
      case LogicalKeyboardKey.arrowDown:
      case LogicalKeyboardKey.arrowUp:
      case LogicalKeyboardKey.contextMenu:
        if (!hidden) return false;
        active(true);
      default:
        return false;
    }
    return true;
  }

  void speed() {
    final index = listenRates.indexOf(player.rate);
    player.chooseRate(listenRates[(index + 1) % listenRates.length]);
  }

  Future<void> menu(
    BuildContext context,
    String title,
    bool more,
    bool compact,
  ) async {
    final w = context.words;
    await focusMenu(
      context,
      player.r,
      more: more,
      tv: true,
      inset: EdgeInsets.fromLTRB(92, 60, 92, compact ? 334 : 386),
      actions: more
          ? [
              (w.readerListenVoice, () => listenVoices(context, player, title)),
              (w.readerListenSpeed, () => listenSpeed(context, player)),
              (w.readerListenSleepTimer, () => listenSleep(context, player)),
            ]
          : const [],
    );
  }

  Widget stage(
    BuildContext context,
    ValueListenable<double?> preview,
    LibrarySession session,
    CatalogBook book,
  ) {
    final w = context.words;
    final motionTime = motion(context, 200);
    return AnimatedContainer(
      duration: motionTime,
      curve: Curves.easeOut,
      padding: EdgeInsets.fromLTRB(
        240,
        hidden && motionTime != Duration.zero ? 255 : 12,
        240,
        hidden && motionTime != Duration.zero ? 255 : 405,
      ),
      child: player.error != null || player.ended
          ? Center(
              child: text(
                player.ended
                    ? w.readerListenEndOfBook
                    : w.readerListenTvNoVoice,
                player.ended ? 54 : 44,
                book: true,
              ),
            )
          : ValueListenableBuilder<double?>(
              valueListenable: preview,
              builder: (c, f, _) {
                final showText = f != null || hidden;
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    ExcludeSemantics(
                      excluding: !showText,
                      child: AnimatedOpacity(
                        opacity: showText ? 1 : 0,
                        duration: motionTime,
                        child: ListenPassage(player, true, preview: f),
                      ),
                    ),
                    if (!showText)
                      Center(
                        child: LayoutBuilder(
                          builder: (c, b) => AnimatedScale(
                            scale: player.playing ? 1 : .91,
                            duration: motion(c, 410),
                            curve: Curves.easeOutCubic,
                            child: BookCover(
                              session,
                              book,
                              b.maxHeight.clamp(1, 432),
                              lifted: true,
                            ),
                          ),
                        ),
                      ),
                  ],
                );
              },
            ),
    );
  }
}
