import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/faded_picture.dart';
import 'artwork.dart';
import 'device_style.dart';
import 'display_options.dart';
import 'front/cover_faces.dart';
import 'held_shape.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listening/heard_cover.dart';
import 'listening/heard_page.dart';
import 'listening/heard_words.dart';
import 'listening_controls.dart';
import 'listening_dock.dart';
import 'listening_layout.dart';
import 'page_tone.dart';
import 'player_lift_layout.dart';
import 'player_motion.dart';
import 'player_seat.dart';
import 'portrait_dock.dart';
import 'themes/listen.dart';

class PlayerLift extends StatefulWidget {
  const PlayerLift(
    this.session,
    this.item, {
    required this.open,
    required this.row,
    required this.collapse,
    super.key,
  });

  final LibrarySession session;
  final ListeningItem item;
  final ValueChanged<Rect?> open;
  final Widget row;
  final double collapse;

  @override
  State<PlayerLift> createState() => _PlayerLift();
}

class _PlayerLift extends State<PlayerLift>
    with SingleTickerProviderStateMixin {
  late final rise = AnimationController.unbounded(vsync: this);
  Rect? origin;
  bool holding = false;
  double travel = 0;

  @override
  void dispose() {
    rise.dispose();
    super.dispose();
  }

  Rect window(double amount) =>
      DockOpening.lift(origin!, MediaQuery.sizeOf(context), amount);

  void begin(DragStartDetails details) {
    if (ModalRoute.isCurrentOf(context) != true) return;
    final box = context.findRenderObject()! as RenderBox;
    origin = box.localToGlobal(Offset.zero) & box.size;
    rise.stop();
    travel = rise.value;
    holding = true;
  }

  void drag(DragUpdateDetails event) {
    if (!holding) return;
    final limit = origin!.top;
    travel = (travel - event.delta.dy).clamp(0.0, math.max(0.0, limit));
    if (!MediaQuery.disableAnimationsOf(context)) rise.value = travel;
  }

  void finish([DragEndDetails? end]) {
    if (!holding) return;
    holding = false;
    final speed = end?.primaryVelocity ?? 0;
    if (end != null &&
        ModalRoute.isCurrentOf(context) == true &&
        (speed < -260 || (speed < 120 && travel >= 58))) {
      widget.open(rise.value == 0 ? null : window(rise.value));
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && !holding && ModalRoute.isCurrentOf(context) == true) {
          rise.value = 0;
        }
      });
    } else {
      rise.animateTo(
        0,
        duration: motion(context, 245),
        curve: Curves.easeOutCubic,
      );
    }
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    excludeFromSemantics: true,
    behavior: HitTestBehavior.opaque,
    dragStartBehavior: DragStartBehavior.down,
    onVerticalDragStart: begin,
    onVerticalDragUpdate: drag,
    onVerticalDragEnd: finish,
    onVerticalDragCancel: finish,
    child: Listener(
      behavior: HitTestBehavior.opaque,
      onPointerCancel: (_) => finish(),
      child: SizedBox(
        height: PortraitDock.height,
        child: AnimatedBuilder(
          animation: rise,
          builder: (context, _) {
            final up = rise.value;
            if (up == 0 || origin == null) {
              return GlassSurface.dock(child: widget.row);
            }
            final frame = window(up);
            return Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned(
                  left: frame.left - origin!.left,
                  top: -up,
                  width: frame.width,
                  height: frame.height,
                  child: IgnorePointer(
                    child: LiftedPlayer(
                      widget.session,
                      widget.item,
                      frame: frame,
                      collapse: widget.collapse,
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    ),
  );
}

class LiftedPlayer extends StatelessWidget {
  const LiftedPlayer(
    this.session,
    this.item, {
    required this.frame,
    required this.collapse,
    this.held,
    super.key,
  });
  final HeldLift? held;
  final LibrarySession session;
  final ListeningItem item;
  final Rect frame;
  final double collapse;

  @override
  Widget build(BuildContext context) {
    final screen = MediaQuery.sizeOf(context);
    final insets = MediaQuery.paddingOf(Navigator.of(context).context);
    final layout = ListeningMetrics(
      viewport: Size(
        screen.width - insets.horizontal,
        screen.height - insets.vertical,
      ),
      screenHeight: screen.height,
      mobile: true,
      typeScale: MediaQuery.textScalerOf(context).scale(1),
      wrapped: item.heard ? ListeningMetrics.credited : 0,
      corners: ListeningMetrics.cornersIn(context),
    );
    final room = frame.height - PortraitDock.height;
    final lift = (room / (screen.height - PortraitDock.height)).clamp(0.0, 1.0);
    final reveal = Curves.easeInOut.transform((room / 300).clamp(0, 1));
    final spread = Curves.easeInOut.transform(((room - 54) / 176).clamp(0, 1));
    final expanded = const Interval(
      .32,
      .49,
      curve: Curves.easeInOut,
    ).transform(lift);
    final carried = held?.carried ?? 1;
    final radius = held?.corner ?? math.min(24 + spread * 14, frame.top * .22);
    final player = item.player;
    final around = Tones.of(context);
    final look = item.voice?.r.look ?? StyleScope.of(context)!.settings;
    final night = pageControlsTone(
      context,
      PageTone.from(context, look).palette(context).background,
    );
    final ink = held == null
        ? Color.lerp(around.ink, night.ink, reveal)!
        : night.ink;
    return ExcludeSemantics(
      child: ExcludeFocus(
        child: ListenableBuilder(
          listenable: player,
          builder: (context, _) => Stack(
            fit: StackFit.expand,
            children: [
              if (reveal < 1 && held == null)
                GlassSurface.dock(
                  radius: radius,
                  child: const SizedBox.expand(),
                ),
              ClipRRect(
                borderRadius: BorderRadius.circular(radius),
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    Positioned(
                      top: 0,
                      left: (frame.width - screen.width) / 2,
                      width: screen.width,
                      height: screen.height,
                      child: Opacity(
                        opacity: reveal * carried,
                        child: ListenTheme(
                          session,
                          item.book,
                          () => look,
                          ceiling: item.heard ? HeardPage.ceiling : null,
                          child: item.heard
                              ? Stack(
                                  fit: StackFit.expand,
                                  children: [
                                    HeardCloth(session, item.book),
                                    const HeardShade(),
                                  ],
                                )
                              : const SizedBox.expand(),
                        ),
                      ),
                    ),
                    CustomMultiChildLayout(
                      delegate: PlayerLiftLayout(
                        layout: layout,
                        screen: screen,
                        insets: insets,
                        playing: player.playing,
                        question: item.voice?.hasParkedQuestion ?? false,
                        rtl: Directionality.of(context) == TextDirection.rtl,
                        spread: spread,
                        expanded: expanded,
                        lift: lift,
                        held: held,
                        seat: PlayerSeat(
                          CoverFaces.shapeOf(session, item.book),
                          heard: item.heard,
                        ),
                      ),
                      children: [
                        LayoutId(
                          id: LiftPart.controls,
                          child: _Inked(
                            held == null ? ink : null,
                            shown: const Interval(.35, 1).transform(carried),
                            tones: night,
                            child: layout.lettered(
                              ListeningControls.lifting(
                                player,
                                title: item.book.title,
                                short: layout.short && !layout.landscape,
                                gapY: layout.gapY,
                                expanded: expanded,
                                lift: lift,
                                collapse: collapse,
                                credit: item.heard
                                    ? player.credit(context.words)
                                    : null,
                                hasBookmarks: !item.heard && !session.offline,
                              ),
                            ),
                          ),
                        ),
                        LayoutId(
                          id: LiftPart.grip,
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              color: ink.withValues(
                                alpha: .42 * spread * expanded,
                              ),
                              borderRadius: BorderRadius.circular(9),
                            ),
                          ),
                        ),
                        LayoutId(
                          id: LiftPart.jacket,
                          child: Hero(
                            tag: ('listening', item.book.id),
                            child: FittedBox(
                              fit: BoxFit.fill,
                              child: item.heard
                                  ? HeardCover(
                                      session,
                                      item.book,
                                      PlayerSeat.room(layout),
                                    )
                                  : BookCover(
                                      session,
                                      item.book,
                                      layout.height,
                                      lifted: true,
                                      cut: CoverCut.whole,
                                      most: layout.broadest,
                                    ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Inked extends StatelessWidget {
  const _Inked(
    this.ink, {
    required this.shown,
    required this.tones,
    required this.child,
  });
  final Color? ink;
  final double shown;
  final Tones tones;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final drawn = ToneScope(tones, child: child);
    return FadedPicture(
      shown,
      child: ink == null
          ? drawn
          : ColorFiltered(
              colorFilter: ColorFilter.mode(ink!, BlendMode.modulate),
              child: drawn,
            ),
    );
  }
}
