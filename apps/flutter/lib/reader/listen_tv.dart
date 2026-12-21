import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'focus/listen_transport.dart';
import 'focus/remote.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'reading_dock.dart';

class TvListen extends StatefulWidget {
  const TvListen(
    this.session,
    this.book,
    this.player, {
    required this.dock,
    this.minimize,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  final ReadingDock dock;
  final VoidCallback? minimize;

  @override
  State<TvListen> createState() => _TvListenState();
}

class _TvListenState extends State<TvListen> {
  final collapse = FocusNode(debugLabel: 'Minimize player');
  Timer? idle;
  bool hidden = false;
  bool transport = true;
  ListenController get player => widget.player;
  bool get pinned =>
      !player.playing ||
      player.r.look.enabled('detail') ||
      MediaQuery.accessibleNavigationOf(context) ||
      ModalRoute.of(context)?.isCurrent != true;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    schedule();
  }

  @override
  void didUpdateWidget(TvListen oldWidget) {
    super.didUpdateWidget(oldWidget);
    schedule();
  }

  void schedule() {
    if (pinned || !transport) {
      hidden = false;
      idle?.cancel();
      idle = null;
    } else if (!hidden) {
      idle ??= Timer(const Duration(milliseconds: 4500), () {
        idle = null;
        if (mounted && !pinned && transport) setState(() => hidden = true);
      });
    }
  }

  void active(bool onTransport) {
    transport = onTransport;
    idle?.cancel();
    idle = null;
    if (hidden) setState(() => hidden = false);
    schedule();
  }

  @override
  void dispose() {
    idle?.cancel();
    collapse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => BookLight(
    widget.session,
    widget.book,
    Stack(
      fit: StackFit.expand,
      children: [
        AnimatedContainer(
          duration: motion(context, 260),
          color: hidden ? Colors.black : Colors.transparent,
        ),
        SafeArea(
          child: RemotePlayer(
            widget.session,
            widget.book,
            player.r,
            dock: widget.dock,
            listen: ListenTransport(player, hidden, active),
            minimize: widget.minimize != null ? collapse : null,
          ),
        ),
        if (!hidden && widget.minimize != null)
          Positioned(
            top: MediaQuery.paddingOf(context).top + 12,
            left: MediaQuery.paddingOf(context).left + 24,
            child: action(
              context.words.studyMinimize,
              Icons.keyboard_arrow_down_rounded,
              widget.minimize!,
              focusNode: collapse,
              tv: true,
            ),
          ),
      ],
    ),
    immersive: true,
    dim: .14,
  );
}
