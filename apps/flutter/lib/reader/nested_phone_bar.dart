import 'package:flutter/material.dart';

import 'destinations.dart';
import 'dock_scroll.dart';
import 'mini_player.dart';
import 'phone_bar.dart';
import 'primary_bar.dart';

class NestedPhoneBar extends StatefulWidget {
  const NestedPhoneBar(this.tabs, this.player, {super.key});
  final PrimaryBar tabs;
  final MiniPlayer? player;
  @override
  State<NestedPhoneBar> createState() => _NestedPhoneBarState();
}

class _NestedPhoneBarState extends State<NestedPhoneBar> {
  final dock = DockScroll();
  ScrollNotificationObserverState? observer;
  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final next = ScrollNotificationObserver.maybeOf(context);
    if (next == observer) return;
    observer?.removeListener(onScroll);
    observer = next;
    observer?.addListener(onScroll);
  }

  @override
  void didUpdateWidget(NestedPhoneBar old) {
    super.didUpdateWidget(old);
    if (widget.player == null) dock.resetTravel();
    if (widget.tabs.selected != old.tabs.selected ||
        widget.tabs.searching != old.tabs.searching) {
      dock.restore();
    }
  }

  void onScroll(ScrollNotification event) {
    if (event is! ScrollUpdateNotification ||
        ModalRoute.isCurrentOf(context) != true) {
      return;
    }
    if (dock.update(context, event, hasPlayer: widget.player != null)) {
      setState(() {});
    }
  }

  @override
  void dispose() {
    observer?.removeListener(onScroll);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tabs = widget.tabs;
    final player = widget.player;
    if (player == null) return tabs;
    return PhoneBar(
      nav: tabs,
      dest: tabs.selected ?? Destination.home,
      compact: dock.compact,
      restore: () => setState(dock.restore),
      searching: tabs.searching,
      back: () => Navigator.maybePop(context),
      search: tabs.search!,
      player: (collapse) => MiniPlayer(
        player.session,
        player.item,
        player.open,
        key: player.key,
        collapse: collapse,
      ),
    );
  }
}
