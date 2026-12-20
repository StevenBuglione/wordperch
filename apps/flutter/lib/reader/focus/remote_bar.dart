import 'dart:async';

import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_options.dart';
import '../page_icons.dart';
import '../reading_session.dart';
import 'listen_transport.dart';
import 'menu.dart';
import 'progress.dart';
import 'remote_key.dart';
import 'remote_track.dart';

typedef PageActions = ({
  VoidCallback hide,
  VoidCallback contents,
  VoidCallback? ask,
  VoidCallback xray,
  void Function(bool more, bool compact) menu,
});

class RemoteBar extends StatelessWidget {
  const RemoteBar(
    this.session,
    this.book,
    this.r,
    this.nodes,
    this.preview, {
    required this.page,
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
  final ListenTransport? listen;
  final bool atTrack;
  final VoidCallback confirm;
  final ValueChanged<double> seek;
  static const modes = [
    PlayerTarget.focus,
    PlayerTarget.listen,
    PlayerTarget.page,
  ];
  @override
  Widget build(BuildContext context) {
    final narration = listen?.player;
    final speaking = narration?.playing ?? false;
    final mode = page != null
        ? PlayerTarget.page
        : listen != null
        ? PlayerTarget.listen
        : PlayerTarget.focus;
    final w = context.words;
    final style = StyleScope.of(context)?.settings.chrome;
    bool option(String key) => style?.enabled(key, fallback: false) ?? false;
    final compact = option('compactPlayer');
    final chapter = r.chapter(r.href);
    final heading = chapter == null
        ? w.readerThisSection
        : w.readerNumberedChapter(chapter);
    void menu(bool more) {
      if (listen != null) {
        unawaited(listen!.menu(context, book.title, more, compact));
        return;
      }
      if (page != null) {
        page!.menu(more, compact);
        return;
      }
      unawaited(
        focusMenu(
          context,
          r,
          more: more,
          tv: true,
          inset: EdgeInsets.fromLTRB(92, 60, 92, compact ? 334 : 386),
        ),
      );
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
      selected: RemoteBar.modes.contains(target) ? target == mode : null,
    );
    final title = Expanded(
      child: Row(
        children: [
          if (option('playerArt') && !compact) ...[
            BookCover(session, book, 70),
            gap(18),
          ],
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (chapter != null) ...[
                  text(heading, compact ? 23 : 26, color: muted, lines: 1),
                  gap(8),
                ],
                text(
                  book.title,
                  compact ? 40 : 52,
                  bold: true,
                  lines: compact ? 1 : 2,
                  height: 1.06,
                ),
              ],
            ),
          ),
        ],
      ),
    );
    final spacing = compact ? 14.0 : 20.0;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        atTrack
            ? ProgressPopover(r, tv: true, player: narration)
            : const SizedBox.shrink(),
        Row(
          children: [
            title,
            gap(spacing),
            if (page == null) ...[
              key(
                PlayerTarget.previous,
                w.readerChromeBackSentence,
                () => narration != null ? narration.skip(-1) : r.sentence(-1),
                icon: PageIcon.backSentence,
              ),
              gap(spacing),
              key(
                PlayerTarget.play,
                speaking ? w.readerPlaybackPause : w.readerChromePlay,
                narration?.toggle ?? r.toggle,
              ),
              gap(spacing),
              key(
                PlayerTarget.ahead,
                w.readerChromeAheadSentence,
                () => narration != null ? narration.skip(1) : r.sentence(1),
                icon: PageIcon.aheadSentence,
              ),
              gap(spacing),
            ],
            Expanded(
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  if (page == null)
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
                  gap(spacing),
                  key(
                    PlayerTarget.more,
                    w.readerChromeMore,
                    () => menu(true),
                    icon: PageIcon.ellipsis,
                  ),
                  gap(spacing),
                  key(
                    PlayerTarget.display,
                    w.settingsDisplay,
                    () => menu(false),
                    icon: PageIcon.type,
                  ),
                ],
              ),
            ),
          ],
        ),
        gap(compact ? 10 : 20),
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
        gap(compact ? 12 : 24),
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Semantics(
              container: true,
              label: w.clientReadingMode,
              child: GlassSurface(
                child: Padding(
                  padding: const EdgeInsets.all(6),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      key(PlayerTarget.focus, w.settingsFocus, () {
                        if (mode != PlayerTarget.focus) {
                          page?.hide();
                          r.mode(true);
                        }
                      }),
                      gap(16),
                      key(PlayerTarget.listen, w.settingsListen, () {
                        page?.hide();
                        if (narration == null) r.listen();
                      }),
                      gap(16),
                      key(PlayerTarget.page, w.settingsPage, () {
                        if (page == null) r.mode(false);
                      }),
                    ],
                  ),
                ),
              ),
            ),
            if (page case final p?) ...[
              gap(22),
              Flexible(
                child: Align(
                  widthFactor: 1,
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        key(
                          PlayerTarget.contents,
                          w.tvReaderContents,
                          p.contents,
                          icon: PageIcon.list,
                          caption: true,
                        ),
                        if (p.ask != null) ...[
                          gap(16),
                          key(
                            PlayerTarget.ask,
                            w.tvReaderAskPage,
                            p.ask!,
                            icon: PageIcon.messageCircle,
                            caption: true,
                          ),
                          gap(16),
                          key(
                            PlayerTarget.xray,
                            w.tvReaderXray,
                            p.xray,
                            icon: PageIcon.sparkles,
                            caption: true,
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ],
        ),
      ],
    );
  }
}
