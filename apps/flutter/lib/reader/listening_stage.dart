import 'dart:math' as math;
import 'package:material_ui/material_ui.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/floating.dart';
import '../ui/hand_speed.dart';
import 'artwork.dart';
import 'chat/phone_passage.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_menu.dart';
import 'listen_passage.dart';
import 'listening_arrival.dart';
import 'listening_controls.dart';
import 'listening_layout.dart';
import 'live/clear.dart';
import 'mode_transition.dart';
import 'music/dock.dart';
import 'music/picker.dart';
import 'page_room.dart';
import 'passage_shade.dart';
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
    final standaloneMode = display.mobile;
    Future<void> explore() async {
      p.pause();
      if (!mounted || ModalRoute.isCurrentOf(context) != true) return;
      await openXray(context, widget.session, widget.book, p.r, listening: p);
    }

    final reading = <(String, IconData, VoidCallback)>[
      if (d.chooseMode case final choose? when !standaloneMode)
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
      if (d.talk case final talk? when display.mobile)
        (w.readerTalk, Icons.graphic_eq, talk),
      if (p.r.music case final music? when music.offered)
        (
          w.musicTitle,
          Icons.music_note_outlined,
          () => music.on
              ? showMusicCard(
                  anchor,
                  music,
                  origin: AlignmentDirectional.bottomEnd,
                )
              : openMusic(anchor, music.session, music.choices),
        ),
    ];
    await listenTools(
      anchor,
      p,
      widget.book.title,
      reading: reading,
      close: widget.close,
    );
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), p = widget.player, w = context.words;
    final ink = Tones.of(context).ink, cornered = pageMeetsEdges(context);
    return LayoutBuilder(
      builder: (context, b) {
        final h = b.maxHeight, width = b.maxWidth;
        final available = MediaQuery.sizeOf(context).height;
        final layout = ListeningMetrics(
          viewport: Size(width, h),
          screenHeight: available,
          mobile: d.mobile,
          typeScale: MediaQuery.textScalerOf(context).scale(1),
          corners: ListeningMetrics.cornersIn(context),
        );
        final landscape = layout.landscape, phone = layout.phone;
        final short = layout.short;
        final gapY = layout.gapY, height = layout.height;
        final question = PhoneQuestionSlot.of(context);
        final mode = widget.status != null || readAlong;
        Widget controls(double lift) => FloatingHere(
          child: KeepClear(
            child: layout.lettered(
              ListeningControls(
                p,
                lift: lift,
                title: widget.book.title,
                more: cornered ? null : tools,
                bookmark: widget.bookmark,
                contents: widget.dock.contents,
                short: short && !landscape,
                gapY: gapY,
              ),
            ),
          ),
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
            curve: flight != null && route is ReaderRoute<Object?>
                ? route.jacketCurve
                : Curves.fastOutSlowIn,
            reverseCurve: flight,
            flightShuttleBuilder: flight?.jacket,
            createRectTween: route is ReaderRoute<Object?>
                ? route.jacket
                : (a, b) => RectTween(begin: a, end: b),
            tag: ('listening', widget.book.id),
            child: BookCover(
              widget.session,
              widget.book,
              height,
              lifted: true,
              cut: CoverCut.whole,
              most: layout.broadest,
            ),
          ),
        );
        final panel = HandDetector(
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
                    child: KeepClear(
                      child:
                          widget.status ??
                          Press(
                            w.settingsListen,
                            switchView,
                            ListenPassage(p, false),
                            grow: false,
                            radius: 20,
                          ),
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
        final body = landscape
            ? Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  SizedBox(
                    width: layout.cover(width),
                    child: Center(child: panel),
                  ),
                  SizedBox(width: layout.gap(width)),
                  SizedBox(width: layout.controls(width), child: controls(1)),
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
                      ArrivingControls(
                        route: route,
                        phone: phone,
                        distance: math.min(available * .65, height * 1.42),
                        buildControls: controls,
                      )
                    else
                      controls(1),
                  ],
                ),
              );
        return Stack(
          children: [
            if (cornered)
              Positioned.fill(child: PassageShade(p.r, shown: mode)),
            Positioned.fill(
              child: ListeningLayout(
                body: body,
                index: widget.index,
                horizontal: layout.horizontal,
                foot: layout.foot,
                top: layout.top(question != null),
              ),
            ),
            if (question case final bar? when !cornered)
              Positioned(
                left: 12,
                width: (width - 132) / 2,
                top: 0,
                child: ModeArrival.reveal(context, bar),
              ),
            if (!cornered)
              Align(
                alignment: Alignment.topCenter,
                child: Semantics(
                  container: true,
                  child: Press(
                    w.studyMinimize,
                    widget.minimize,
                    SizedBox(
                      width: 100,
                      height: 44,
                      child: Center(
                        child: ArrivingGrip(
                          route: route,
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
                ),
              ),
          ],
        );
      },
    );
  }
}
