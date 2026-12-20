import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/phone_transport.dart';
import 'artwork.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_options.dart';
import 'listening_dock.dart';

class MiniPlayer extends StatelessWidget {
  const MiniPlayer(
    this.session,
    this.item,
    this.expand, {
    super.key,
    this.compact = false,
  });
  final LibrarySession session;
  final ListeningItem item;
  final VoidCallback expand;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final w = context.words;
    final p = item.player;
    final tv = d.couch;
    final height = tv
        ? 84.0
        : d.mobile
        ? 50.0
        : 62.0;
    final actionSize = tv ? 68.0 : 48.0;
    final cover = Hero(
      createRectTween: (a, b) => RectTween(begin: a, end: b),
      tag: ('listening', item.book.id),
      child: BookCover(session, item.book, height - 14),
    );
    return _Lift(
      expand: expand,
      child: GlassSurface(
        child: SizedBox(
          height: height,
          child: ListenableBuilder(
            listenable: p,
            builder: (context, _) {
              final running = p.playing || p.remaining > 0;
              return Padding(
                padding: EdgeInsets.symmetric(horizontal: tv ? 12 : 5),
                child: Row(
                  children: [
                    if (d.panelLayout) ...[
                      PhoneTransport(
                        w.clientPreviousSentence,
                        TransportMark.previous,
                        () => p.skip(-1),
                        mini: true,
                      ),
                      PhoneTransport(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running ? TransportMark.pause : TransportMark.play,
                        p.toggle,
                        mini: true,
                      ),
                      PhoneTransport(
                        w.clientNextSentence,
                        TransportMark.next,
                        () => p.skip(1),
                        mini: true,
                      ),
                      gap(14),
                    ] else if (!d.mobile && !d.narrow) ...[
                      circle(
                        w.clientPreviousSentence,
                        Icons.fast_rewind_rounded,
                        () => p.skip(-1),
                        flat: true,
                        size: actionSize,
                      ),
                      circle(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                        p.toggle,
                        flat: true,
                        size: actionSize,
                      ),
                      circle(
                        w.clientNextSentence,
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
                          padding: EdgeInsets.only(left: tv ? 12 : 8),
                          child: Row(
                            spacing: tv
                                ? 20
                                : d.short
                                ? 7
                                : 10,
                            children: [
                              cover,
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
                                            : compact
                                            ? 16
                                            : 17,
                                        bold: true,
                                        lines: 1,
                                        tracking: -.3,
                                      ),
                                    ),
                                    if (MediaQuery.textScalerOf(
                                          context,
                                        ).scale(1) <
                                        1.35)
                                      Flexible(
                                        child: text(
                                          w.libraryChapter(p.r.section + 1),
                                          tv
                                              ? 19
                                              : d.short
                                              ? 13
                                              : compact
                                              ? 14
                                              : 15,
                                          lines: 1,
                                          color: muted,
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
                      ),
                    ),
                    if (!d.mobile && !d.narrow)
                      action(
                        '${p.rate.toStringAsFixed(1)}×',
                        null,
                        () => listenSpeed(context, p),
                        flat: true,
                        tv: tv,
                      )
                    else if (d.mobile)
                      PhoneTransport(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running ? TransportMark.pause : TransportMark.play,
                        p.toggle,
                        mini: true,
                      )
                    else
                      circle(
                        running ? w.readerPlaybackPause : w.settingsPlay,
                        running
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                        p.toggle,
                        flat: true,
                        size: actionSize,
                      ),
                    if (!compact && d.mobile)
                      PhoneTransport(
                        w.clientNextSentence,
                        TransportMark.next,
                        () => p.skip(1),
                        mini: true,
                      )
                    else if (!compact && (d.mobile || d.narrow))
                      circle(
                        w.clientNextSentence,
                        Icons.fast_forward_rounded,
                        () => p.skip(1),
                        flat: true,
                        size: actionSize,
                      ),
                  ],
                ),
              );
            },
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
