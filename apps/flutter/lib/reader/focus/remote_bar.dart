import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_options.dart';
import '../page_icons.dart';
import '../reading_dock.dart';
import '../reading_session.dart';
import '../xray.dart';
import 'listen_transport.dart';
import 'menu.dart';
import 'progress.dart';
import 'remote_key.dart';
import 'remote_modes.dart';
import 'remote_track.dart';

typedef PageActions = ({
  VoidCallback hide,
  VoidCallback contents,
  VoidCallback? ask,
  VoidCallback xray,
  void Function(BuildContext trigger, bool more) menu,
});

class RemoteBar extends StatelessWidget {
  const RemoteBar(
    this.session,
    this.book,
    this.r,
    this.nodes,
    this.preview, {
    required this.page,
    required this.dock,
    required this.listen,
    required this.atTrack,
    required this.confirm,
    required this.seek,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final Map<PlayerTarget, FocusNode> nodes;
  final ValueNotifier<double?> preview;
  final PageActions? page;
  final ReadingDock? dock;
  final ListenTransport? listen;
  final bool atTrack;
  final VoidCallback confirm;
  final ValueChanged<double> seek;
  @override
  Widget build(BuildContext context) {
    final narration = listen?.player;
    final speaking = narration?.playing ?? false;
    final w = context.words;
    final style = StyleScope.of(context)?.settings.chrome;
    bool option(String key) => style?.enabled(key, fallback: false) ?? false;
    final compact = option('compactPlayer');
    final chapter = r.chapter(r.href);
    final heading = chapter == null
        ? w.readerThisSection
        : w.readerNumberedChapter(chapter);
    void menu(bool more) {
      final target = more ? PlayerTarget.more : PlayerTarget.display;
      final trigger = nodes[target]?.context ?? context;
      if (listen != null) {
        unawaited(listen!.menu(trigger, book.title, more));
        return;
      }
      if (page != null) {
        page!.menu(trigger, more);
        return;
      }
      unawaited(focusMenu(trigger, r, more: more, tv: true));
    }

    Widget key(
      PlayerTarget target,
      String label,
      VoidCallback action, {
      PageIcon? icon,
      bool caption = false,
    }) => RemoteKey(
      target,
      nodes[target]!,
      label,
      action,
      icon: icon,
      caption: caption,
      pausedIcon: speaking,
    );
    final contents = page?.contents ?? dock?.contents;
    final ask = page?.ask ?? dock?.ask;
    final xray = page != null ? (ask == null ? null : page!.xray) : dock?.xray;
    final more = key(
      PlayerTarget.more,
      w.readerChromeMore,
      () => menu(true),
      icon: PageIcon.ellipsis,
    );
    final display = key(
      PlayerTarget.display,
      w.settingsDisplay,
      () => menu(false),
      icon: PageIcon.type,
    );
    final spacing = compact ? 12.0 : 20.0;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (atTrack) ProgressPopover(r, tv: true, player: narration),
        if (page == null) ...[
          Row(
            children: [
              Expanded(
                child: Row(
                  children: [
                    if (option('playerArt') &&
                        !compact &&
                        narration == null) ...[
                      BookCover(session, book, 62),
                      gap(18),
                    ],
                    Expanded(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(
                            book.title,
                            compact ? 32 : 36,
                            bold: true,
                            lines: 1,
                          ),
                          if (chapter != null) ...[
                            gap(4),
                            text(
                              heading,
                              26,
                              color: muted,
                              lines: 1,
                              phone: PhoneText.heading,
                            ),
                          ],
                        ],
                      ),
                    ),
                    gap(20),
                  ],
                ),
              ),
              key(
                PlayerTarget.previous,
                w.readerChromeBackSentence,
                () => narration != null ? narration.skip(-1) : r.sentence(-1),
                icon: PageIcon.backSentence,
              ),
              gap(32),
              key(
                PlayerTarget.play,
                speaking ? w.readerPlaybackPause : w.readerChromePlay,
                narration?.toggle ?? r.toggle,
              ),
              gap(32),
              key(
                PlayerTarget.ahead,
                w.readerChromeAheadSentence,
                () => narration != null ? narration.skip(1) : r.sentence(1),
                icon: PageIcon.aheadSentence,
              ),
              Expanded(
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  spacing: spacing,
                  children: [
                    Flexible(
                      child: key(
                        PlayerTarget.speed,
                        narration == null
                            ? w.tvReaderWpm(r.wpm)
                            : '${narration.rate.toStringAsFixed(1)}×',
                        listen?.speed ??
                            () => r.paceStep(
                              (r.look.speedIndex + 1) % r.look.speeds.length,
                            ),
                      ),
                    ),
                    more,
                    display,
                  ],
                ),
              ),
            ],
          ),
          gap(spacing),
        ],
        RemoteTrack(
          r,
          nodes[PlayerTarget.track]!,
          preview,
          heading,
          label: option('playerProgress'),
          player: narration,
          status: narration != null && narration.sleep != 0
              ? sleepLabel(narration.sleep)
              : null,
          confirm: confirm,
          jump: seek,
        ),
        gap(compact ? 8 : 12),
        GlassSurface(
          child: Padding(
            padding: const EdgeInsets.all(8),
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 8,
                children: [
                  RemoteModes(r, nodes, hide: page?.hide),
                  if (contents != null)
                    key(
                      PlayerTarget.contents,
                      w.tvReaderContents,
                      contents,
                      icon: PageIcon.list,
                      caption: true,
                    ),
                  if (ask != null)
                    key(
                      PlayerTarget.ask,
                      w.tvReaderAskPage,
                      ask,
                      icon: PageIcon.messageCircle,
                      caption: true,
                    ),
                  if (xray != null)
                    key(
                      PlayerTarget.xray,
                      w.tvReaderXray,
                      narration == null
                          ? xray
                          : () => openXray(
                              context,
                              session,
                              book,
                              r,
                              listening: narration,
                            ),
                      icon: PageIcon.sparkles,
                      caption: true,
                    ),
                  if (page != null) ...[more, display],
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
