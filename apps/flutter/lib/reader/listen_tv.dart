import 'dart:async';
import 'package:flutter/material.dart';
import '../kit.dart';
import '../data/catalog.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'focus/remote.dart';
import 'focus/listen_transport.dart';

/// Only the transport fades out during speech. Opening a menu, examining the
/// timeline, or moving to the mode row keeps the controls on screen.
class TvListen extends StatefulWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  @override
  State<TvListen> createState() => _TvListenState();
}

class _TvListenState extends State<TvListen> {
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
    // Word boundaries repaint the passage, but don't restart the idle clock.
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
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: base,
    child: RemotePlayer(
      widget.session,
      widget.book,
      player.r,
      listen: ListenTransport(player, hidden, active),
    ),
  );
}
