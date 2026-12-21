import 'package:material_ui/material_ui.dart';

import 'destinations.dart';
import 'phone_bar.dart';
import 'primary_bar.dart';
import 'shelf_player.dart';

class NestedPhoneBar extends StatelessWidget {
  const NestedPhoneBar(this.tabs, this.player, {super.key});
  final PrimaryBar tabs;
  final ShelfPlayer? player;

  @override
  Widget build(BuildContext context) => ScrollingPhoneBar(
    nav: tabs,
    dest: tabs.selected ?? Destination.home,
    searching: tabs.searching,
    back: () => Navigator.maybePop(context),
    search: tabs.search!,
    player: player?.atCollapse,
  );
}
