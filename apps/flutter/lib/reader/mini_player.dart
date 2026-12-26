import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/named_line.dart';
import '../ui/phone_transport.dart';
import 'artwork.dart';
import 'components.dart';
import 'held_bar.dart';
import 'held_book.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_options.dart';
import 'listening/heard_cover.dart';
import 'listening/heard_words.dart';
import 'listening/skip_key.dart';
import 'listening_dock.dart';
import 'player_lift.dart';
import 'portrait_dock.dart';
import 'shelf_player.dart';

class MiniPlayer extends ShelfPlayer {
  const MiniPlayer(
    this.session,
    this.item,
    this.open, {
    required this.choose,
    super.key,
    this.collapse = 0,
  });
  final LibrarySession session;
  final ListeningItem item;
  final ValueChanged<Rect?> open;
  final ValueChanged<HeldMove> choose;
  void expand() => open(null);
  final double collapse;
  bool get compact => collapse == 1;

  @override
  String get listeningBook => item.book.id;
  @override
  String? get restingBook => item.player.canPause ? null : item.book.id;
  @override
  Listenable get sound => item.player;
  @override
  Widget atCollapse(double fraction) => MiniPlayer(
    session,
    item,
    open,
    choose: choose,
    key: key,
    collapse: fraction,
  );

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final p = item.player;
    final back = skipKey(w, p.moves, ahead: false);
    final ahead = skipKey(w, p.moves, ahead: true);
    final tv = d.couch;
    final portrait = d.mobile && !d.short;
    final height = tv
        ? 84.0
        : portrait
        ? PortraitDock.height
        : d.mobile
        ? 50.0
        : 62.0;
    final actionSize = tv ? 68.0 : 48.0;
    final hero = Hero(
      createRectTween: (a, b) => RectTween(begin: a, end: b),
      tag: ('listening', item.book.id),
      child: item.heard
          ? HeardCover(
              session,
              item.book,
              portrait ? item.seat : Size.square(height - 14),
            )
          : BookCover(
              session,
              item.book,
              portrait ? PortraitDock.seat.height : height - 14,
              cut: CoverCut.seated,
            ),
    );
    final cover = portrait
        ? SizedBox.fromSize(
            size: item.seat,
            child: Center(child: hero),
          )
        : hero;
    Widget row({VoidCallback? choices, bool jacket = true}) => SizedBox(
      height: height,
      child: ListenableBuilder(
        listenable: p,
        builder: (context, _) {
          final running = p.canPause;
          return Padding(
            padding: EdgeInsets.symmetric(horizontal: tv ? 12 : 5),
            child: Row(
              children: [
                if (d.panelLayout) ...[
                  PhoneTransport(
                    back.label,
                    TransportMark.previous,
                    () => p.skip(-1),
                    mini: true,
                    symbol: back.symbol,
                  ),
                  PhoneTransport(
                    running ? w.readerPlaybackPause : w.settingsPlay,
                    running ? TransportMark.pause : TransportMark.play,
                    p.toggle,
                    mini: true,
                  ),
                  PhoneTransport(
                    ahead.label,
                    TransportMark.next,
                    () => p.skip(1),
                    mini: true,
                    symbol: ahead.symbol,
                  ),
                  gap(14),
                ] else if (!d.mobile) ...[
                  circle(
                    back.label,
                    Icons.fast_rewind_rounded,
                    () => p.skip(-1),
                    flat: true,
                    size: actionSize,
                  ),
                  circle(
                    running ? w.readerPlaybackPause : w.settingsPlay,
                    running ? Icons.pause_rounded : Icons.play_arrow_rounded,
                    p.toggle,
                    flat: true,
                    size: actionSize,
                  ),
                  circle(
                    ahead.label,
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
                      padding: EdgeInsetsDirectional.only(start: tv ? 12 : 8),
                      child: Row(
                        spacing: tv
                            ? 20
                            : d.short
                            ? 7
                            : 10,
                        children: [
                          if (jacket)
                            cover
                          else
                            SizedBox.fromSize(size: item.seat),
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
                                        : d.short
                                        ? 15
                                        : portrait
                                        ? 17
                                        : 17,
                                    height: portrait ? 1.15 : 1.26,
                                    weight: portrait
                                        ? FontWeight.w500
                                        : FontWeight.w600,
                                    lines: 1,
                                    tracking: -.3,
                                  ),
                                ),
                                if (MediaQuery.textScalerOf(context).scale(1) <
                                    1.35)
                                  Flexible(
                                    child: NamedLine(
                                      p.shortIn(w) ?? p.bookLeft(w) ?? '',
                                      tv
                                          ? 19
                                          : d.short
                                          ? 13
                                          : portrait
                                          ? 14
                                          : 15,
                                      height: portrait ? 1.16 : 1.26,
                                      lines: 1,
                                      color: portrait
                                          ? GlassSurface.quiet(
                                              context,
                                              Tones.of(context).coverCaption,
                                            )
                                          : muted,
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
                    held: choices,
                  ),
                ),
                if (!d.mobile)
                  Builder(
                    builder: (trigger) => action(
                      '${p.rate.toStringAsFixed(1)}×',
                      null,
                      () => listenSpeed(trigger, p),
                      flat: true,
                      tv: tv,
                    ),
                  )
                else
                  PhoneTransport(
                    running ? w.readerPlaybackPause : w.settingsPlay,
                    running ? TransportMark.pause : TransportMark.play,
                    p.toggle,
                    mini: true,
                  ),
                if (!compact && d.mobile)
                  _RetractingSkip(
                    collapse,
                    PhoneTransport(
                      ahead.label,
                      TransportMark.next,
                      () => p.skip(1),
                      mini: true,
                      symbol: ahead.symbol,
                    ),
                  ),
              ],
            ),
          );
        },
      ),
    );
    if (portrait) {
      return HeldBar(
        HeldBook.listening(session, item),
        inset: 13,
        row: row(jacket: false),
        bar: (choices) => PlayerLift(
          session,
          item,
          open: open,
          row: row(choices: choices),
          collapse: collapse,
        ),
        carriesCover: true,
        lifted: (lift) => LiftedPlayer(
          session,
          item,
          frame: lift.frame,
          collapse: collapse,
          held: lift,
        ),
        open: open,
        choose: choose,
      );
    }
    return _Lift(
      expand: expand,
      child: GlassSurface(overArtwork: portrait, child: row()),
    );
  }
}

class _RetractingSkip extends StatelessWidget {
  const _RetractingSkip(this.collapse, this.child);

  final double collapse;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final moving = collapse > 0;
    return ExcludeFocus(
      excluding: moving,
      child: ExcludeSemantics(
        excluding: moving,
        child: IgnorePointer(
          ignoring: moving,
          child: Align(
            widthFactor: 1 - collapse,
            alignment: AlignmentDirectional.centerStart,
            child: Transform.scale(
              scale: 1 - collapse,
              alignment: AlignmentDirectional.centerStart,
              child: Opacity(
                opacity: (1 - collapse * 1.5).clamp(0, 1),
                child: child,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Lift extends StatefulWidget {
  const _Lift({required this.expand, required this.child});
  final VoidCallback expand;
  final Widget child;
  @override
  State<_Lift> createState() => _LiftState();
}

class _LiftState extends State<_Lift> {
  double travel = 0;
  bool dragging = false;

  void settle([DragEndDetails? end]) {
    if (!dragging) return;
    final velocity = end?.primaryVelocity ?? 0;
    final open =
        end != null && (velocity < -260 || (velocity < 120 && travel >= 58));
    setState(() {
      dragging = false;
      travel = 0;
    });
    if (open) widget.expand();
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    excludeFromSemantics: true,
    onVerticalDragStart: (_) => setState(() => dragging = true),
    onVerticalDragUpdate: (event) => setState(() {
      travel = (travel - event.delta.dy).clamp(0.0, 240.0);
    }),
    onVerticalDragEnd: settle,
    onVerticalDragCancel: settle,
    child: Listener(
      onPointerCancel: (_) => settle(),
      child: TweenAnimationBuilder<double>(
        duration: dragging ? Duration.zero : motion(context, 240),
        curve: Curves.easeOutCubic,
        tween: Tween(end: MediaQuery.disableAnimationsOf(context) ? 0 : travel),
        builder: (_, amount, child) => Transform.translate(
          offset: Offset(0, -amount / (1 + amount / 85)),
          child: Transform.scale(scale: 1 + amount / 4900, child: child),
        ),
        child: widget.child,
      ),
    ),
  );
}
