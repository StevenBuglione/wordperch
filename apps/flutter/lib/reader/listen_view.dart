import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/cover_size.dart';
import '../kit.dart';
import 'artwork.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_tv.dart';
import 'listening_stage.dart';
import 'now_playing.dart';
import 'page_room.dart';
import 'player_pull.dart';
import 'reading_dock.dart';
import 'reading_session.dart';
import 'themes/listen.dart';
import 'words_ahead.dart';
import 'workspace_control.dart';

class ListenView extends StatefulWidget {
  const ListenView(
    this.reader,
    this.session,
    this.book,
    this.close,
    this.dock, {
    required this.back,
    this.resume,
    this.bookmark,
    this.index,
    this.minimize,
    this.transferred,
    this.ready,
    this.tapped,
    super.key,
  });
  final ReadingSession reader;
  final CatalogBook book;
  final LibrarySession session;
  String get title => book.title;
  final VoidCallback close, back;
  final ReadingDock dock;
  final Widget? bookmark, index;
  final ListenController? resume;
  final ValueChanged<ListenController>? minimize;
  final bool Function()? transferred;
  final ValueChanged<ListenController?>? ready;
  final VoidCallback? tapped;
  @override
  State<ListenView> createState() => _ListenView();
}

class _ListenView extends State<ListenView>
    with WidgetsBindingObserver
    implements Minimizable {
  late final player = widget.resume ?? ListenController(widget.reader);
  Object? announced;
  void announce() {
    final failure = player.serverFailure;
    if (failure == announced) return;
    announced = failure;
    if (failure == null || !mounted) return;
    final w = context.words;
    toast(context, switch (failure.code) {
      'book_private' => w.listenFallbackPrivate,
      'speech_consent_required' => w.listenFallbackConsent,
      'speech_out_of_credit' => w.listenFallbackCredit,
      _ => w.listenFallbackOther,
    });
  }

  @override
  void minimize() {
    widget.minimize?.call(player);
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    player.addListener(announce);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.ready?.call(player);
    });
    widget.reader.narrating = () => player.playing;
    widget.reader.setNarration = (play) {
      if (play != player.playing) player.toggle();
    };
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final couch = displayOf(context).couch;
    if (couch) player.settle();
    final words = context.words;
    Future<Uint8List?> cover(int size) async =>
        (await widget.session.cover(widget.book.id, size))?.bytes;
    player.showOutside(
      () => NowPlaying(
        player,
        () => player.chapterIn(words) ?? words.readerOpeningPages,
        () => cover(CoverSize.full),
      ),
      couch
          ? null
          : (
              (
                chapter: () => player.chapterIn(words),
                play: words.readerChromePlay,
                pause: words.readerPlaybackPause,
                back: words.remoteBackSeconds,
                ahead: words.remoteOnSeconds,
                heading: words.musicTitle,
              ),
              cover,
            ),
    );
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      if (player.keepsPlaying) {
        unawaited(player.r.save().catchError((Object _) => false));
      } else {
        player.pause();
      }
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    player.removeListener(announce);

    widget.reader.narrating = null;
    widget.reader.setNarration = null;
    if (widget.transferred?.call() != true) {
      player.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final body = ListenableBuilder(
      listenable: player,
      builder: (c, _) {
        final p = player;
        if (displayOf(c).couch) {
          return TvListen(widget.session, widget.book, p);
        }
        return CallbackShortcuts(
          bindings: {
            const SingleActivator(LogicalKeyboardKey.mediaPlayPause): p.toggle,
            const SingleActivator(LogicalKeyboardKey.mediaTrackPrevious): () =>
                p.skip(-1),
            const SingleActivator(LogicalKeyboardKey.mediaTrackNext): () =>
                p.skip(1),
            const SingleActivator(LogicalKeyboardKey.escape): widget.back,
            if (widget.minimize != null)
              const SingleActivator(LogicalKeyboardKey.keyM, control: true):
                  minimize,
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                p.skip(-1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                p.skip(1),
            const SingleActivator(LogicalKeyboardKey.space): p.toggle,
          },
          child: Focus(
            autofocus: true,
            child: _lit(
              context,
              SafeArea(
                child: ListeningStage(
                  widget.session,
                  widget.book,
                  p,
                  minimize: widget.minimize == null ? widget.close : minimize,
                  close: widget.close,
                  dock: widget.dock,
                  bookmark: widget.bookmark,
                  index: widget.index,
                  status: p.remaining > 0
                      ? _UpNext(p)
                      : p.error != null
                      ? Notice(p.error!, retry: p.toggle)
                      : p.ended
                      ? Center(
                          child: text(
                            context.words.readerListenEndOfBook,
                            24,
                            label: true,
                            phone: PhoneText.heading,
                          ),
                        )
                      : null,
                ),
              ),
            ),
          ),
        );
      },
    );
    final d = displayOf(context);
    final stage = widget.minimize == null || d.couch
        ? body
        : PlayerPull(minimize: minimize, child: body);
    if (!d.mobile) return stage;
    final contrast =
        Tones.of(context) == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    return ToneScope(contrast ? Tones.contrast : Tones.phoneDark, child: stage);
  }

  Widget _lit(BuildContext context, Widget stage) => pageMeetsEdges(context)
      ? ListenTheme(
          widget.session,
          widget.book,
          () => player.r.look,
          changes: player.r,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTap: widget.tapped,
            child: stage,
          ),
        )
      : BookLight(
          widget.session,
          widget.book,
          dim: .09,
          immersive: true,
          playing: player.playing,
          stage,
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
          text(
            chapterLine(context.words, player.r, (
                  player.r.following ?? player.r.section + 1,
                  0,
                )) ??
                context.words.readerChapterNext,
            27,
            bold: true,
            phone: PhoneText.title,
          ),
          gap(12),
          text(
            context.words.tvListenStartsIn(player.remaining),
            17,
            color: muted,
          ),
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
