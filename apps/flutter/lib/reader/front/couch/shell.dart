import 'package:material_ui/material_ui.dart';

import '../../../data/tv_people.dart';
import '../../../domain/personalization.dart';
import '../../../kit.dart';
import '../../../ui/couch/film_window.dart';
import '../../../ui/couch/frame.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../couch/people.dart';
import '../../destinations.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../primary_bar.dart';
import '../../session_host.dart';
import 'home_window.dart';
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
    required this.profile,
    required this.settings,
    this.activity,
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
  final VoidCallback profile, settings;
  final Widget? activity, player;

  static List<Destination> tabs(Personalization prefs, {required bool chats}) =>
      Destination.visible(prefs, phone: true, chats: chats);

  @override
  Widget build(BuildContext context) {
    final people = SessionHost.peopleOf(context);
    return people == null
        ? _frame(context, null)
        : ListenableBuilder(
            listenable: people,
            builder: (context, _) => _frame(context, people),
          );
  }

  Widget _frame(BuildContext context, TvPeople? all) {
    final people = all?.now == null ? null : all;
    final words = context.words;
    final device = StyleScope.of(context)?.settings;
    final at = doors.indexWhere((door) => door.item == selected);
    return CouchFrame(
      tabs: [
        for (final (:item, :page) in doors)
          (
            id: item,
            title: item.title(words),
            icon: item.icon,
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
      order: [doors.length, for (var i = 0; i < doors.length; i++) i],
      more: [
        (
          title: words.settingsTitle,
          icon: Icons.settings_outlined,
          run: settings,
        ),
      ],
      reader: _Reader(session, profile, people?.now),
      people: people == null
          ? null
          : (first, close) => PeopleMenu(
              people,
              first: first,
              close: close,
              account: profile,
            ),
      extra: activity,
      hint: device?.menuLearned == false ? words.couchBackForMenu : null,
      learned: device?.learnMenu,
      light: (tab, atTop) => tab == Destination.home
          ? _HomeSky(session, veil: atTop ? 0 : 1)
          : null,
      dock: player,
    );
  }
}

class _HomeSky extends StatelessWidget {
  const _HomeSky(this.session, {required this.veil});
  final LibrarySession session;
  final double veil;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (_, _) => FutureBuilder(
      future: session.home,
      builder: (_, found) => HomeWindow(
        session.trailers,
        child: FilmWindow(
          child: BookSky(session, found.data?.featured, veil: veil),
        ),
      ),
    ),
  );
}

class _Reader extends StatelessWidget {
  const _Reader(this.session, this.open, this.person);
  final TvPerson? person;
  final LibrarySession session;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (_, _) => FutureBuilder(
      future: session.home,
      builder: (context, found) =>
          _named(context, found.data?.readerName ?? ''),
    ),
  );

  Widget _named(BuildContext context, String name) => Press(
    [
      if (name.isNotEmpty) name,
      person != null ? context.words.whoReads : context.words.settingsAccount,
    ].join(', '),
    person != null
        ? () => context.findAncestorStateOfType<CouchFrameState>()?.whoReads()
        : open,
    Builder(
      builder: (context) => Row(
        spacing: 14,
        children: [
          AccountPortrait(name, 50, tint: person?.place ?? 0),
          Expanded(
            child: text(
              name,
              27,
              weight: Standing.of(context) ? FontWeight.w600 : FontWeight.w500,
              tracking: -.3,
              lines: 1,
            ),
          ),
          if (person != null)
            const WpGlyph(Icons.chevron_right_rounded, size: 26),
        ],
      ),
    ),
    radius: 33,
    grow: false,
    focusNode: context.findAncestorStateOfType<CouchFrameState>()?.nameNode,
    beyond: const EdgeInsets.all(8),
  );
}
