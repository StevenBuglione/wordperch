import 'package:material_ui/material_ui.dart';

import '../../../domain/personalization.dart';
import '../../../ui/couch/frame.dart';
import '../../../ui/tones.dart';
import '../../artwork.dart';
import '../../destinations.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';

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

  static List<Destination> tabs(
    Personalization prefs, {
    required bool chats,
  }) => [
    for (final item in Destination.visible(prefs, phone: true, chats: chats))
      if (item != Destination.series && item != Destination.authors) item,
  ];

  static const _floating = {Destination.home, Destination.library};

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
            floats: _floating.contains(item),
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
      light: (atTop) => CouchLight(
        session,
        veil: selected != Destination.home || searching
            ? .72
            : atTop
            ? 0
            : .5,
      ),
      dock: player,
    );
  }
}

class CouchLight extends StatelessWidget {
  const CouchLight(this.session, {required this.veil, super.key});
  final LibrarySession session;
  final double veil;

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      ListenableBuilder(
        listenable: session,
        builder: (_, _) => FutureBuilder(
          future: session.home,
          builder: (_, found) => BookLight(
            session,
            found.data?.featured,
            const SizedBox.expand(),
            dim: .1,
          ),
        ),
      ),
      AnimatedOpacity(
        opacity: veil,
        duration: MediaQuery.disableAnimationsOf(context)
            ? Duration.zero
            : const Duration(milliseconds: 420),
        child: ColoredBox(color: Tones.of(context).canvas),
      ),
    ],
  );
}
