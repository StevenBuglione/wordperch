import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import 'artwork.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'listen_passage.dart';
import 'listening_controls.dart';
import 'listening_layout.dart';
import 'mode_transition.dart';
import 'player_motion.dart';
import 'player_pull.dart';
import 'reading_dock.dart';
import 'xray.dart';

class ListeningStage extends StatefulWidget {
  const ListeningStage(
    this.session,
    this.book,
    this.player, {
    required this.minimize,
    required this.close,
    required this.dock,
    this.bookmark,
    this.index,
    this.status,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final VoidCallback minimize, close;
  final ReadingDock dock;
  final Widget? bookmark, status, index;
  @override
  State<ListeningStage> createState() => _ListeningStage();
}

class _ListeningStage extends State<ListeningStage> {
  bool readAlong = false;
  void switchView() => setState(() => readAlong = !readAlong);
  Future<void> tools(BuildContext anchor) async {
    if (widget.index != null) widget.dock.contents();
    final w = context.words, p = widget.player, d = widget.dock;
    final display = displayOf(context);
    final floating = display.mobile && !display.short;
    Future<void>? closed;
    Future<void> explore() async {
      p.pause();
      if (display.readerChrome) await closed;
      if (!mounted || ModalRoute.isCurrentOf(context) != true) return;
      await openXray(context, widget.session, widget.book, p.r, listening: p);
    }

    final reading = <(String, IconData, VoidCallback)>[
      if (d.chooseMode case final choose?)
        (w.clientReadingMode, Icons.chrome_reader_mode_outlined, choose),
      (
        readAlong ? w.settingsListen : w.clientReviewPassage,
        Icons.menu_book_rounded,
        switchView,
      ),
      if (d.xray case final xray?)
        (
          w.settingsXray,
          Icons.center_focus_strong,
          !display.couch ? explore : xray,
        ),
      if (d.ask case final ask?)
        (w.readerAsk, Icons.chat_bubble_outline_rounded, ask),
    ];
    final voice = (
      w.settingsSectionVoice,
      Icons.record_voice_over_outlined,
      () => listenVoices(context, p, widget.book.title),
    );
    final close = (w.clientCloseBook, Icons.close, widget.close);
    if (floating) {
      final selected = await showGlassMenu<VoidCallback>(
        anchor,
        origin: AlignmentDirectional.bottomEnd,
        width: 252,
        dismiss: MaterialLocalizations.of(context).modalBarrierDismissLabel,
        items: [
          for (final (label, icon, run) in reading)
            GlassMenuItem(run, label, icon),
          null,
          GlassMenuItem(voice.$3, voice.$1, voice.$2),
          sleepSubmenu(context, p),
          null,
          GlassMenuItem(close.$3, close.$1, close.$2),
        ],
      );
      if (mounted && anchor.mounted) selected?.call();
      return;
    }
    final choices = <(String, IconData, VoidCallback)>[
      ...reading,
      voice,
      (
        w.readerListenSleepTimer,
        Icons.bedtime_outlined,
        () => listenSleep(context, p),
      ),
      close,
    ];
    final selected = await showPanel<VoidCallback>(
      context,
      Builder(
        builder: (sheet) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (label, icon, run) in choices)
              Press(
                label,
                () {
                  closed = ModalRoute.of(sheet)?.completed;
                  Navigator.pop(sheet, run);
                },
                Padding(
                  padding: const EdgeInsets.symmetric(
                    vertical: 15,
                    horizontal: 8,
                  ),
                  child: Row(
                    spacing: 16,
                    children: [
                      Icon(icon, color: Tones.of(sheet).ink),
                      Expanded(child: text(label, 18)),
                    ],
                  ),
                ),
              ),
          ],
        ),
      ),
    );
    if (mounted) selected?.call();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), p = widget.player, w = context.words;
    final ink = Tones.of(context).ink;
    return LayoutBuilder(
      builder: (context, b) {
        final h = b.maxHeight, width = b.maxWidth;
        final landscape = h < 480 && width > 530;
        final phone = d.mobile && !landscape;
        final typeScale = MediaQuery.textScalerOf(context).scale(1);
        final short = h <= 630;
        final atLarge = typeScale > 1.28;
        final available = MediaQuery.sizeOf(context).height;
        final maxCover =
            available *
            (landscape
                ? .68
                : phone
                ? .48
                : short
                ? .38
                : .50);
        final question = PhoneQuestionSlot.of(context);
        final mode = widget.status != null || readAlong;
        final gapY = landscape
            ? 18.0
            : short
            ? 6.0
            : phone
            ? available * .025
            : available * .018;
        final reserve = landscape
            ? 0.0
            : (short ? 201.0 : 238.0) + gapY * 2 + (atLarge ? 48 : 0);
        final height = math.max(
          48.0,
          math.min(
            math.min(maxCover, width * (phone && !short ? 1.06 : .99)),
            h - 44 - reserve,
          ),
        );
        final controls = ListeningControls(
          p,
          title: widget.book.title,
          more: tools,
          bookmark: widget.bookmark,
          contents: widget.dock.contents,
          short: short && !landscape,
          gapY: gapY,
        );
        final route = ModalRoute.of(context);
        final flight =
            d.readerChrome && route is ReaderRoute<Object?> && !route.reduced
            ? route.motion
            : null;
        final image = AnimatedScale(
          scale: p.playing ? 1 : .91,
          duration: motion(context, 420),
          curve: Curves.easeOutCubic,
          child: Hero(
            curve: flight == null ? Curves.fastOutSlowIn : PlayerMotion.opening,
            reverseCurve: flight,
            flightShuttleBuilder: flight?.jacket,
            createRectTween: route is ReaderRoute<Object?>
                ? route.jacket
                : (a, b) => RectTween(begin: a, end: b),
            tag: ('listening', widget.book.id),
            child: BookCover(widget.session, widget.book, height, lifted: true),
          ),
        );
        final panel = GestureDetector(
          onHorizontalDragEnd: (e) {
            if ((e.primaryVelocity ?? 0).abs() > 150) {
              p.skip(e.primaryVelocity! < 0 ? 1 : -1);
            }
          },
          child: AnimatedSwitcher(
            duration: motion(context, 250),
            child: mode
                ? SizedBox(
                    height: height,
                    key: const ValueKey('passage'),
                    child:
                        widget.status ??
                        Press(
                          w.settingsListen,
                          switchView,
                          ListenPassage(p, false),
                          grow: false,
                          radius: 20,
                        ),
                  )
                : Press(
                    w.clientReviewPassage,
                    switchView,
                    image,
                    grow: false,
                    radius: 8,
                  ),
          ),
        );
        final horizontal = landscape
            ? 14.0
            : width < 400
            ? 22.0
            : 30.0;
        final body = landscape
            ? Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  SizedBox(
                    width: math.min(width * .36, 260),
                    child: Center(child: panel),
                  ),
                  SizedBox(width: width * .045),
                  SizedBox(width: math.min(348, width * .49), child: controls),
                ],
              )
            : ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 455),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    panel,
                    SizedBox(height: gapY),
                    if (flight != null &&
                        route is ReaderRoute<Object?> &&
                        (route.dockBounds != null || route.lifted != null) &&
                        !mode)
                      AnimatedBuilder(
                        animation: route.animation!,
                        child: controls,
                        builder: (_, child) => Transform.translate(
                          offset: Offset(
                            0,
                            route.controlOffset(
                              math.min(available * .65, height * 1.42),
                              phone: phone,
                            ),
                          ),
                          child: Opacity(
                            opacity: phone
                                ? 1 -
                                      const Interval(
                                        .07,
                                        .29,
                                        curve: Curves.easeOut,
                                      ).transform(route.expansionInset)
                                : 1,
                            child: child,
                          ),
                        ),
                      )
                    else
                      controls,
                  ],
                ),
              );
        return Stack(
          children: [
            Positioned.fill(
              child: ListeningLayout(
                body: body,
                index: widget.index,
                horizontal: horizontal,
                top: landscape
                    ? 20
                    : phone && question != null
                    ? 58
                    : 38,
              ),
            ),
            if (question case final bar?)
              Positioned(
                left: 12,
                width: (width - 132) / 2,
                top: 0,
                child: ModeArrival.reveal(context, bar),
              ),
            Align(
              alignment: Alignment.topCenter,
              child: Press(
                w.studyMinimize,
                widget.minimize,
                SizedBox(
                  width: 100,
                  height: 44,
                  child: Center(
                    child: Container(
                      width: 60,
                      height: 5,
                      decoration: BoxDecoration(
                        color: ink.withValues(alpha: .42),
                        borderRadius: BorderRadius.circular(9),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}
