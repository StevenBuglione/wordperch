import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/reader_slider.dart';
import 'artwork.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'listen_passage.dart';
import 'listen_tv.dart';
import 'listening_stage.dart';
import 'player_pull.dart';
import 'reading_session.dart';

class ListenView extends StatefulWidget {
  const ListenView(
    this.reader,
    this.session,
    this.book,
    this.close,
    this.dock, {
    this.resume,
    this.minimize,
    this.transferred,
    super.key,
  });
  final ReadingSession reader;
  final CatalogBook book;
  final LibrarySession session;
  String get title => book.title;
  final VoidCallback close;
  final Widget dock;
  final ListenController? resume;
  final ValueChanged<ListenController>? minimize;
  final bool Function()? transferred;
  @override
  State<ListenView> createState() => _ListenView();
}

class _ListenView extends State<ListenView> with WidgetsBindingObserver {
  late final player = widget.resume ?? ListenController(widget.reader);
  void minimize() {
    hide?.cancel();
    widget.minimize?.call(player);
  }

  Timer? hide;
  bool hidden = false;
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.reader.narrating = () => player.playing;
    widget.reader.setNarration = (play) {
      if (play != player.playing) player.toggle();
    };
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      player.pause();
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    hide?.cancel();
    widget.reader.narrating = null;
    widget.reader.setNarration = null;
    if (widget.transferred?.call() != true) {
      player.dispose();
    }
    super.dispose();
  }

  void reveal() {
    hide?.cancel();
    if (hidden) setState(() => hidden = false);
    if (MediaQuery.accessibleNavigationOf(context)) return;
    hide = Timer(const Duration(seconds: 4), () {
      if (mounted &&
          player.playing &&
          ModalRoute.of(context)?.isCurrent == true) {
        setState(() => hidden = true);
      }
    });
  }

  void toggle() {
    reveal();
    player.toggle();
  }

  void step(int sign) {
    reveal();
    player.skip(sign);
  }

  @override
  Widget build(BuildContext context) {
    final body = surface();
    if (widget.minimize == null || displayOf(context).couch) return body;
    return PlayerPull(minimize: minimize, child: body);
  }

  Widget surface() => ListenableBuilder(
    listenable: player,
    builder: (c, _) {
      final d = displayOf(c), p = player;
      if (d.couch) {
        return p.remaining > 0
            ? _UpNext(p)
            : TvListen(
                widget.session,
                widget.book,
                p,
                minimize: widget.minimize == null ? null : minimize,
              );
      }
      final shown = !hidden || !p.playing;
      final at = p.track.word(p.r.offset);
      final total = p.track.words.length;
      final speed = action(
        '${p.rate.toStringAsFixed(1)}×',
        null,
        () => listenSpeed(c, p),
        flat: true,
      );
      final options = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          circle(
            context.words.settingsSectionVoice,
            Icons.record_voice_over_outlined,
            () => listenVoices(c, p, widget.title),
            flat: true,
          ),
          circle(
            context.words.readerListenSleepTimer,
            Icons.bedtime_outlined,
            () => listenSleep(c, p),
            flat: true,
            tint: p.sleep == 0 ? white : gold,
          ),
        ],
      );
      final transport = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          circle(
            context.words.clientPreviousSentence,
            Icons.skip_previous_rounded,
            () => step(-1),
            flat: true,
          ),
          gap(14),
          circle(
            p.playing
                ? context.words.readerPlaybackPause
                : context.words.settingsPlay,
            p.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
            toggle,
            size: d.short ? 50 : 62,

            primary: true,
          ),
          gap(14),
          circle(
            context.words.clientNextSentence,
            Icons.skip_next_rounded,
            () => step(1),
            flat: true,
          ),
        ],
      );
      return CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.mediaPlayPause): toggle,
          const SingleActivator(LogicalKeyboardKey.mediaTrackPrevious): () =>
              step(-1),
          const SingleActivator(LogicalKeyboardKey.mediaTrackNext): () =>
              step(1),
          const SingleActivator(LogicalKeyboardKey.escape): widget.close,
          if (widget.minimize != null)
            const SingleActivator(LogicalKeyboardKey.keyM, control: true):
                minimize,
          ...{
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () => step(-1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () => step(1),
            const SingleActivator(LogicalKeyboardKey.space): toggle,
          },
          if (!shown) ...{
            const SingleActivator(LogicalKeyboardKey.select): toggle,
            const SingleActivator(LogicalKeyboardKey.enter): toggle,
            const SingleActivator(LogicalKeyboardKey.arrowDown): reveal,
            const SingleActivator(LogicalKeyboardKey.arrowUp): reveal,
          },
        },
        child: Focus(
          autofocus: true,
          child: BookLight(
            widget.session,
            shown ? widget.book : null,
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
              child: Column(
                children: [
                  if (shown)
                    Row(
                      children: [
                        if (widget.minimize != null)
                          circle(
                            context.words.studyMinimize,
                            Icons.keyboard_arrow_down_rounded,
                            minimize,
                            flat: true,
                          ),
                        Expanded(
                          child: Column(
                            children: [
                              text(widget.title, 16, bold: true, lines: 1),
                              text(
                                context.words.libraryChapter(p.r.section + 1),
                                14,
                                color: muted,
                              ),
                            ],
                          ),
                        ),
                        if (d.short) Expanded(flex: 2, child: widget.dock),
                        circle(
                          context.words.clientCloseBook,
                          Icons.close,
                          widget.close,
                          flat: true,
                        ),
                      ],
                    ),
                  Expanded(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () {
                        if (hidden) {
                          reveal();
                        } else if (p.playing) {
                          setState(() => hidden = true);
                        }
                      },
                      onHorizontalDragEnd: (e) {
                        if ((e.primaryVelocity ?? 0).abs() > 150) {
                          step(e.primaryVelocity! < 0 ? 1 : -1);
                        }
                      },
                      child: p.remaining > 0
                          ? _UpNext(player)
                          : p.error != null
                          ? Notice(p.error!, retry: toggle)
                          : p.ended
                          ? Center(
                              child: text(
                                context.words.readerListenEndOfBook,
                                28,
                                book: true,
                              ),
                            )
                          : !shown || d.short
                          ? ListenPassage(player, false)
                          : ListeningStage(widget.session, widget.book, player),
                    ),
                  ),
                  if (shown && p.remaining == 0)
                    ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 784),
                      child: Column(
                        children: [
                          Row(
                            children: [
                              text(p.track.clock(at, p.rate), 13, color: muted),
                              Expanded(
                                child: ReaderSlider(
                                  label: 'Chapter position',
                                  value: p.position,
                                  onChanged: p.seek,
                                ),
                              ),
                              text(
                                '−${p.track.clock(total - at, p.rate)}',
                                13,
                                color: muted,
                              ),
                            ],
                          ),
                          if (d.w < 500) ...[
                            transport,
                            Row(
                              mainAxisAlignment: MainAxisAlignment.spaceBetween,
                              children: [speed, options],
                            ),
                          ] else
                            Row(
                              children: [
                                Expanded(
                                  child: Align(
                                    alignment: Alignment.centerLeft,
                                    child: speed,
                                  ),
                                ),
                                transport,
                                Expanded(
                                  child: Align(
                                    alignment: Alignment.centerRight,
                                    child: options,
                                  ),
                                ),
                              ],
                            ),
                        ],
                      ),
                    ),
                  if (!d.short && shown && p.remaining == 0) ...[
                    gap(6),
                    widget.dock,
                  ],
                  if (!shown)
                    LinearProgressIndicator(
                      value: p.position,
                      color: gold,
                      backgroundColor: glass,
                      minHeight: 2,
                    ),
                ],
              ),
            ),
          ),
        ),
      );
    },
  );
}

class _UpNext extends StatelessWidget {
  const _UpNext(this.player);
  final ListenController player;
  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      child: Column(
        children: [
          text('Chapter ${player.r.section + 2}', 27, bold: true),
          gap(12),
          text('Starting in ${player.remaining}', 17, color: muted),
          gap(16),
          Wrap(
            spacing: 14,
            runSpacing: 10,
            children: [
              action(
                context.words.libraryContinue,
                Icons.play_arrow,
                player.advance,
                primary: true,
                first: true,
              ),
              action(context.words.clientStayHere, Icons.pause, () {
                player.pause();
                player.skip(-1);
              }),
            ],
          ),
        ],
      ),
    ),
  );
}
