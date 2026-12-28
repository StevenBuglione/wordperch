import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/faded_glass.dart';
import '../ui/glass_menu.dart';
import '../ui/hand_speed.dart';
import '../ui/phone_transport.dart';
import 'artwork.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'page_room.dart';
import 'themes/listen.dart';

class PhoneListeningGuide extends StatefulWidget {
  const PhoneListeningGuide(
    this.session,
    this.book,
    this.player, {
    required this.detail,
    required this.scope,
    required this.change,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final String scope;
  final bool detail;
  final ValueChanged<String> change;
  final Widget child;

  @override
  State<PhoneListeningGuide> createState() => _PhoneListeningGuideState();
}

class _PhoneListeningGuideState extends State<PhoneListeningGuide> {
  double? pull;

  void close() {
    if (ModalRoute.isCurrentOf(context) == true) Navigator.pop(context);
  }

  void release(double velocity) {
    final distance = pull ?? 0;
    if (velocity > 750 || (distance > 88 && velocity >= -150)) {
      close();
    } else {
      reset();
    }
  }

  void reset() => setState(() => pull = null);

  Future<void> choose(BuildContext anchor) async {
    final w = context.words;
    final result = await showGlassMenu<String>(
      anchor,
      dismiss: w.readerMore,
      items: [
        GlassMenuItem(
          'page',
          w.settingsPage,
          Icons.article_outlined,
          checked: widget.scope == 'page',
        ),
        GlassMenuItem(
          'chapter',
          w.notesOrderChapter,
          Icons.format_list_bulleted,
          checked: widget.scope == 'chapter',
        ),
        GlassMenuItem(
          'book',
          w.readerLayoutBook,
          Icons.menu_book_rounded,
          checked: widget.scope == 'book',
        ),
      ],
    );
    if (mounted && result != null && result != widget.scope) {
      widget.change(result);
    }
  }

  Widget buttons(BuildContext context) {
    final w = context.words;
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        GlassSurface(
          child: circle(
            w.clientCloseXRay,
            Icons.keyboard_arrow_down,
            close,
            flat: true,
          ),
        ),
        Builder(
          builder: (anchor) => GlassSurface(
            child: circle(
              w.readerMore,
              Icons.more_horiz,
              () => choose(anchor),
              flat: true,
              menu: true,
            ),
          ),
        ),
      ],
    );
  }

  Widget header(BuildContext context, EdgeInsets safe, bool short) {
    return HandDetector(
      behavior: HitTestBehavior.opaque,
      onVerticalDragUpdate: (event) =>
          setState(() => pull = math.max(0, (pull ?? 0) + event.delta.dy)),
      onVerticalDragCancel: reset,
      onVerticalDragEnd: (event) => release(event.primaryVelocity ?? 0),
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          safe.left + 18,
          safe.top + 6,
          safe.right + 18,
          0,
        ),
        child: Stack(
          alignment: Alignment.topCenter,
          children: [
            _GuideTransport(widget.session, widget.book, widget.player, short),
            _Reveal(buttons(context)),
          ],
        ),
      ),
    );
  }

  Widget stage(
    BuildContext context,
    EdgeInsets safe,
    bool short,
    double y,
    double inset,
  ) {
    return Stack(
      children: [
        Positioned(
          left: 0,
          right: 0,
          top: 0,
          height: y,
          child: header(context, safe, short),
        ),
        Positioned(
          top: y,
          left: safe.left + inset - 8,
          right: safe.right + inset - 8,
          bottom: math.max(12, safe.bottom - 14),
          child: _Reveal(
            GlassSurface(
              radius: UiCorner.sheet,
              child: MediaQuery.removePadding(
                context: context,
                removeBottom: true,
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(14, 9, 14, 0),
                  child: widget.child,
                ),
              ),
            ),
            lift: true,
          ),
        ),
      ],
    );
  }

  Widget _lit(BuildContext context, Widget stage) => pageMeetsEdges(context)
      ? ListenTheme(
          widget.session,
          widget.book,
          () => widget.player.r.look,
          changes: widget.player.r,
          child: stage,
        )
      : BookLight(
          widget.session,
          widget.book,
          dim: .09,
          immersive: true,
          playing: widget.player.playing,
          stage,
        );

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final scale = MediaQuery.textScalerOf(context).scale(1);
    final reduce = MediaQuery.disableAnimationsOf(context);
    return Material(
      color: Tones.of(context).navigationCanvas,
      child: _lit(
        context,
        LayoutBuilder(
          builder: (c, b) {
            final h = b.maxHeight;
            final usable = math.max(0.0, h - safe.top - safe.bottom);
            final short = h < 520 && b.maxWidth >= 530;
            final reserve = short && scale <= 1.2
                ? 124.0
                : math.max(254.0, 288 - safe.bottom);
            final extra = scale > 1.25 || widget.detail;
            final resting = math.min(usable - reserve, h * .675 - safe.top);
            final top = extra
                ? usable * (short ? .49 : .51)
                : math.max(usable * .51, resting);
            final inset = b.maxWidth < 400 ? 16.0 : 20.0;
            final visible = reduce ? 0.0 : (pull ?? 0).clamp(0.0, h * .45);
            return AnimatedSlide(
              offset: Offset(0, visible / math.max(1.0, h)),
              duration: pull == null ? motion(c, 230) : Duration.zero,
              curve: Curves.easeOutCubic,
              child: TweenAnimationBuilder<double>(
                duration: motion(c, 320),
                curve: Curves.easeOutCubic,
                tween: Tween(end: top / math.max(1.0, usable)),
                builder: (context, fraction, _) => stage(
                  context,
                  safe,
                  short,
                  safe.top + usable * fraction,
                  inset,
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

class _Reveal extends StatelessWidget {
  const _Reveal(this.child, {this.lift = false});
  final Widget child;
  final bool lift;
  @override
  Widget build(BuildContext context) {
    final progress = ModalRoute.of(context)?.animation;
    if (progress == null || MediaQuery.disableAnimationsOf(context)) {
      return child;
    }
    final alpha = progress.drive(
      CurveTween(
        curve: Interval(lift ? .44 : .57, 1, curve: Curves.easeOutCubic),
      ),
    );
    return FadedGlass.over(
      alpha,
      lift
          ? SlideTransition(
              position: Tween(
                begin: const Offset(0, .16),
                end: Offset.zero,
              ).animate(alpha),
              child: child,
            )
          : child,
    );
  }
}

class _GuideTransport extends StatelessWidget {
  const _GuideTransport(this.session, this.book, this.player, this.short);
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final bool short;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final scale = MediaQuery.textScalerOf(context).scale(1);
    return LayoutBuilder(
      builder: (c, b) {
        final top = short ? 14.0 : 40.0;
        final titleHeight = (short ? 20.0 : 22.0) * scale * 1.2;
        final space = b.maxHeight - top - titleHeight - (short ? 78 : 90);
        final full = MediaQuery.sizeOf(c).height * (short ? .27 : .23);
        final art = math.min(full, space);
        final title = b.maxHeight > titleHeight + 116;
        final tight = b.maxHeight < 116;
        return Column(
          children: [
            if (art >= 52) ...[
              gap(top),
              Hero(
                tag: ('listening', book.id),
                createRectTween: (a, b) => RectTween(begin: a, end: b),
                child: SizedBox(
                  height: art,
                  child: FittedBox(
                    child: BookCover(
                      session,
                      book,
                      full,
                      lifted: true,
                      cut: CoverCut.whole,
                    ),
                  ),
                ),
              ),
              gap(short ? 8 : 18),
            ] else if (!tight)
              gap(46),
            _Reveal(
              Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (title) ...[
                    BesideGlass(
                      text(
                        book.title,
                        short ? 20 : 22,
                        label: true,
                        lines: 1,
                        align: TextAlign.center,
                        height: 1.2,
                      ),
                    ),
                    gap(short ? 6 : 12),
                  ],
                  if (b.maxHeight >= 56)
                    ListenableBuilder(
                      listenable: player,
                      builder: (c, _) => GlassSurface.dock(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 10),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            spacing: tight ? 0 : 14,
                            children: [
                              PhoneTransport(
                                w.clientPreviousSentence,
                                TransportMark.previous,
                                () => player.skip(-1),
                                mini: true,
                                size: 28,
                              ),
                              PhoneTransport(
                                player.canPause
                                    ? w.readerPlaybackPause
                                    : w.settingsPlay,
                                player.canPause
                                    ? TransportMark.pause
                                    : TransportMark.play,
                                player.toggle,
                                mini: true,
                                size: 30,
                              ),
                              PhoneTransport(
                                w.clientNextSentence,
                                TransportMark.next,
                                () => player.skip(1),
                                mini: true,
                                size: 28,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}
