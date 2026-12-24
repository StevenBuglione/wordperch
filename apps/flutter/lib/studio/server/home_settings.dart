import 'package:material_ui/material_ui.dart';

import '../../reader/settings/heading.dart';
import 'director.dart';
import 'facts.dart';
import 'family.dart';
import 'home_card.dart';
import 'live_tile.dart';
import 'settings_list.dart';
import 'settings_shell.dart';
import 'words.dart';

class ServerHomeC extends StatefulWidget {
  const ServerHomeC(
    this.facts, {
    this.arrives = false,
    this.openLetter,
    this.letterOpen = false,
    super.key,
  });
  final HomeFacts facts;
  final bool arrives, letterOpen;
  final ValueChanged<Rect>? openLetter;

  @override
  State<ServerHomeC> createState() => _ServerHomeCState();
}

class _ServerHomeCState extends State<ServerHomeC>
    with SingleTickerProviderStateMixin {
  late final director = HomeDirector(clock: this, state: widget.facts.state);
  final _scene = GlobalKey();
  bool _opened = false;

  HomeFacts get facts => widget.facts;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    if (_opened && director.still == still) return;
    _opened = true;
    director.open(still: still, arrives: widget.arrives);
  }

  @override
  void didUpdateWidget(ServerHomeC old) {
    super.didUpdateWidget(old);
    director
      ..become(facts.state)
      ..give(open: widget.letterOpen);
  }

  @override
  void dispose() {
    director.dispose();
    super.dispose();
  }

  void _show(Widget page) => openPreference<void>(context, page).ignore();

  void _act() {
    if (facts.state != HomeState.update) return;
    final open = widget.openLetter;
    if (open == null) return _show(UpdatesPage(facts));
    final box = _scene.currentContext!.findRenderObject()! as RenderBox;
    open(
      SceneCard.fit
          .letterAt(box.size.width)
          .shift(box.localToGlobal(Offset.zero)),
    );
  }

  @override
  Widget build(BuildContext context) =>
      ServerShell('Your server', [_card(context), ..._groups()], closes: true);

  Widget _card(BuildContext context) {
    final words = homeWords(facts);
    final still = MediaQuery.disableAnimationsOf(context);
    final said = CardWords(
      key: ValueKey(words.title),
      words.title,
      words.note,
      action: words.action,
      act: _act,
      later: words.later,
    );
    return SceneCard(
      director,
      facts,
      scene: _scene,
      picture: birdWords(facts),
      tapBird: _act,
      words: still ? said : NewsChange(child: said),
    );
  }

  List<Widget> _groups() {
    Widget line(
      ServerPlace place,
      String title,
      String? value, {
      Widget? page,
      int badge = 0,
    }) => SettingsLine(
      title,
      value: value,
      badge: badge,
      leading: LiveTile(place, clock: director, facts: facts),
      open: () {
        if (page != null) _show(page);
      },
    );
    return [
      SettingsGroup([
        line(
          ServerPlace.people,
          'People',
          peopleWords(facts),
          page: PeoplePage(facts),
        ),
        line(ServerPlace.libraries, 'Libraries', libraryWords(facts)),
        if (facts.gifts.contains(Gift.music))
          line(ServerPlace.music, 'Music', '2 folders'),
        line(
          ServerPlace.plugins,
          'Plugins',
          facts.gifts.isEmpty ? 'None yet' : '${facts.gifts.length}',
          page: PluginsPage(facts),
        ),
      ]),
      SettingsGroup([
        line(
          ServerPlace.backups,
          'Backups',
          switch (facts.state) {
            HomeState.trouble => 'Didn’t finish',
            _ when !facts.backedUp => 'First one tonight',
            _ => 'Last night',
          },
          page: BackupsPage(facts),
          badge: facts.state == HomeState.trouble ? 1 : 0,
        ),
        line(
          ServerPlace.updates,
          'Updates',
          facts.newer ?? 'Up to date',
          page: UpdatesPage(facts),
          badge: facts.newer == null ? 0 : 1,
        ),
        line(
          ServerPlace.problems,
          'Problems',
          facts.problems == 0 ? 'None' : '${facts.problems}',
        ),
      ]),
      SettingsGroup([
        line(ServerPlace.name, 'Server name', facts.name),
        line(ServerPlace.advanced, 'Advanced', null),
      ]),
    ];
  }
}

class NewsChange extends StatelessWidget {
  const NewsChange({required this.child, super.key});
  final Widget child;
  static const _takes = Duration(milliseconds: 420);

  @override
  Widget build(BuildContext context) => AnimatedSize(
    duration: _takes,
    curve: Curves.easeOutCubic,
    alignment: Alignment.topCenter,
    child: AnimatedSwitcher(
      duration: _takes,
      switchInCurve: const Interval(.35, 1, curve: Curves.easeOut),
      switchOutCurve: const Interval(.65, 1, curve: Curves.easeIn),
      layoutBuilder: (now, before) =>
          Stack(alignment: Alignment.topCenter, children: [...before, ?now]),
      child: child,
    ),
  );
}
