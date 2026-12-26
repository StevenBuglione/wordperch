import 'package:material_ui/material_ui.dart';

import 'destinations.dart';
import 'library_session.dart';
import 'phone_bar.dart';
import 'primary_bar.dart';
import 'shelf_player.dart';
import 'wide/nested.dart';

class NestedPhoneBar extends StatelessWidget {
  const NestedPhoneBar(this.session, this.tabs, this.player, {super.key});
  final LibrarySession session;
  final PrimaryBar tabs;
  final ShelfPlayer? player;

  @override
  Widget build(BuildContext context) => switch (WideBody.of(context)) {
    WideBody(:final page, :final seat) => WideNested(
      session,
      tabs,
      page,
      held: player,
      seat: seat,
    ),
    null => ScrollingPhoneBar(
      nav: tabs,
      dest: tabs.selected ?? Destination.home,
      searching: tabs.searching,
      back: () => Navigator.maybePop(context),
      search: tabs.search!,
      player: player?.atCollapse,
    ),
  };
}
