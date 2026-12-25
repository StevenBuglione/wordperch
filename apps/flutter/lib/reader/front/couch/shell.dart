import 'package:material_ui/material_ui.dart';

import '../../../domain/personalization.dart';
import '../../../ui/couch/frame.dart';
import '../../destinations.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import 'lit.dart';

typedef CouchDoor = ({Destination item, Widget page});

class CouchShell extends StatelessWidget {
  const CouchShell(
    this.session, {
    required this.doors,
    required this.search,
    required this.selected,
    required this.searching,
    required this.select,
    required this.find,
    required this.step,
    required this.account,
    this.player,
    super.key,
  });
  final LibrarySession session;
  final List<CouchDoor> doors;
  final Widget search;
  final Destination selected;
  final bool searching;
  final ValueChanged<Destination> select;
  final VoidCallback find;
  final bool Function() step;
  final Widget account;
  final Widget? player;

  static List<Destination> tabs(Personalization prefs, {required bool chats}) =>
      Destination.visible(prefs, phone: true, chats: chats);

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final at = doors.indexWhere((door) => door.item == selected);
    return CouchFrame(
      tabs: [
        for (final (:item, :page) in doors)
          (
            id: item,
            title: item.title(words),
            icon: null,
            page: page,
            floats: item != Destination.ask && item != Destination.notebook,
          ),
        (
          id: 'search',
          title: words.appTabSearch,
          icon: Icons.search,
          page: search,
          floats: true,
        ),
      ],
      chosen: searching
          ? doors.length
          : at < 0
          ? 0
          : at,
      choose: (index) =>
          index == doors.length ? find() : select(doors[index].item),
      step: step,
      account: account,
      light: (_) => _HomeSky(session),
      dock: player,
    );
  }
}

class _HomeSky extends StatelessWidget {
  const _HomeSky(this.session);
  final LibrarySession session;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (_, _) => FutureBuilder(
      future: session.home,
      builder: (_, found) => BookSky(session, found.data?.featured),
    ),
  );
}
