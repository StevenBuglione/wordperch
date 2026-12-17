import '../features/accounts/profile.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../features/ask/history.dart';
import '../kit.dart';
import '../presets.dart';
import 'destination.dart';
import 'navigation.dart';

class AppChrome extends StatelessWidget {
  const AppChrome(this.visit, this.d, this.child, {super.key});
  final Visit visit;
  final Display d;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final tab = visit.chrome;
    final editor = visit.scene == Scene.blank && !d.split;
    final visible = tab != null && !editor;
    final browse = tab == Branch.home || tab == Branch.library;
    final answer =
        visit.scene == Scene.answer ||
        {
          Destination.sceneModels,
          Destination.sceneCatalog,
          Destination.sceneSource,
          Destination.sceneNote,
        }.contains(visit.target);
    final shortChat = d.short && tab == Branch.ask;
    return Scaffold(
      backgroundColor: base,
      drawer: d.mobile && tab == Branch.ask ? ChatDrawer(d) : null,
      drawerEdgeDragWidth: d.short ? 82 : 36,
      body: Stack(
        fit: StackFit.expand,
        children: [
          if (tab == Branch.ask ||
              (tab == Branch.notes &&
                  !const {
                    Destination.books,
                    Destination.editor,
                    Destination.outline,
                    Destination.block,
                  }.contains(visit.target)))
            Light(
              tab == Branch.ask ? visit.id : 0,
              dim: answer
                  ? .81
                  : tab == Branch.notes
                  ? .54
                  : 0,
            ),
          if (tab == Branch.library) const Light(0, dim: .76),
          if (browse && d.mobile)
            Padding(
              padding: EdgeInsets.only(bottom: d.footer - 8),
              child: child,
            )
          else
            child,
          if (browse && d.mobile)
            Positioned(
              left: 0,
              right: 0,
              bottom: d.footer - 9,
              height: 22,
              child: const _EdgeFade([Color(0x000a0a0b), base]),
            ),
          if (browse)
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              height: d.header,
              child: const _EdgeFade([Color(0x880a0a0b), Color(0x000a0a0b)]),
            ),
          if (visible && (!d.mobile || browse) && !(answer && d.couch))
            _Header(d, tab, answer),
          if ((visible || visit.target.area == Area.live) &&
              d.mobile &&
              MediaQuery.viewInsetsOf(context).bottom == 0)
            Positioned(
              bottom: d.bottom + 4,
              left: shortChat ? null : 0,
              right: shortChat ? d.side : 0,
              child: Center(child: _Tabs(d, tab ?? Branch.ask)),
            ),
        ],
      ),
    );
  }
}

class _EdgeFade extends StatelessWidget {
  const _EdgeFade(this.colors);
  final List<Color> colors;
  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: colors,
        ),
      ),
    ),
  );
}

class _Tabs extends StatelessWidget {
  const _Tabs(this.d, this.active);
  final Display d;
  final Branch active;
  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      for (final branch in Branch.values)
        Semantics(
          selected: branch == active,
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: d.mobile
                  ? (d.short
                        ? 1
                        : d.w < 390
                        ? 4
                        : 7)
                  : 0,
            ),
            child: Press(
              branch.label,
              () => context.read<AppNavigation>().select(branch),
              d.mobile
                  ? _TabIcon(branch, active == branch, d.short)
                  : _TabText(d, branch, active == branch),
            ),
          ),
        ),
    ],
  );
}

class _TabIcon extends StatelessWidget {
  const _TabIcon(this.branch, this.selected, this.short);
  final Branch branch;
  final bool selected, short;
  @override
  Widget build(BuildContext context) => Container(
    width: short ? 56 : 68,
    height: 44,
    decoration: pane(fill: selected ? glass : Colors.transparent),
    child: Icon(
      switch (branch) {
        Branch.home => Icons.home_outlined,
        Branch.library => Icons.auto_stories_outlined,
        Branch.ask => Icons.chat_bubble_outline_rounded,
        Branch.notes => Icons.edit_note_rounded,
      },
      size: 22,
      color: selected ? white : muted,
    ),
  );
}

class _TabText extends StatelessWidget {
  const _TabText(this.d, this.branch, this.selected);
  final Display d;
  final Branch branch;
  final bool selected;
  @override
  Widget build(BuildContext context) => Container(
    height: d.couch ? 72 : 52,
    padding: EdgeInsets.symmetric(
      horizontal: d.couch
          ? 30
          : d.narrow
          ? 10
          : 22,
    ),
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        gap(9),
        text(
          branch.label,
          d.couch
              ? 26
              : d.narrow
              ? 15
              : 17,
          bold: selected,
          color: selected ? white : muted,
        ),
        gap(9),
        Container(
          width: d.couch ? 42 : 24,
          height: 2,
          color: selected ? gold : Colors.transparent,
        ),
      ],
    ),
  );
}

class _Header extends StatelessWidget {
  const _Header(this.d, this.tab, this.answer);
  final Display d;
  final Branch tab;
  final bool answer;
  @override
  Widget build(BuildContext context) {
    final margin = d.mobile
        ? 16.0
        : d.couch
        ? 100.0
        : d.narrow
        ? 12.0
        : 64.0;
    final nav = context.read<AppNavigation>();
    return Positioned(
      top: d.top,
      left: margin,
      right: margin + (d.mobile ? d.side : 0),
      height: d.header - d.top,
      child: Stack(
        alignment: Alignment.center,
        children: [
          if (!d.mobile) _Tabs(d, tab),
          if (tab == Branch.ask && !d.couch && !d.narrow)
            Align(
              alignment: Alignment.centerLeft,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (answer)
                    circle('Back', Icons.chevron_left, nav.back, flat: true),
                  circle(
                    'Recent chats',
                    Icons.short_text_rounded,
                    () => history(context, d),
                    flat: true,
                  ),
                ],
              ),
            ),
          Align(
            alignment: Alignment.centerRight,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (tab == Branch.home || tab == Branch.library)
                  circle(
                    'Search library',
                    Icons.search,
                    () => nav.go(Destination.find),
                    flat: true,
                    size: d.couch ? 62 : 44,
                  )
                else if (!d.couch)
                  circle(
                    tab == Branch.ask ? 'New chat' : 'New note',
                    Icons.edit_outlined,
                    () {
                      if (tab == Branch.ask) {
                        nav.data.contextBook = null;
                        nav.open(Scene.ask);
                      } else {
                        nav.data.create();
                        nav.open(Scene.blank);
                      }
                    },
                    flat: true,
                  ),
                if (!d.narrow) gap(13),
                _Profile(d),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Profile extends StatelessWidget {
  const _Profile(this.d);
  final Display d;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    return Press(
      'Reading profile',
      () => nav.go(Destination.profile),
      Container(
        width: d.couch ? 62 : 44,
        height: d.couch ? 62 : 44,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(color: gold),
          gradient: const RadialGradient(
            colors: [Color(0xff526e9c), Color(0xff0c1d37)],
          ),
        ),
        alignment: Alignment.center,
        child: text(context.read<Profile>().name[0], d.couch ? 28 : 17),
      ),
    );
  }
}
