import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/personalization.dart';
import '../kit.dart';
import '../ui/faded_glass.dart';
import '../ui/navigation_mark.dart';
import '../ui/phone_tabs.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'destinations.dart';
import 'i18n/language.dart';

class PrimaryBar extends StatelessWidget {
  const PrimaryBar({
    super.key,
    required this.prefs,
    required this.selected,
    required this.select,
    required this.homeTab,
    required this.notebookTab,
    required this.chats,
    this.ask,
    this.search,
    this.searching = false,
    this.sidebar = false,
    this.nested = false,
    this.leading,
    this.account,
  });
  final Personalization prefs;
  final Destination? selected;
  final ValueChanged<Destination> select;
  final FocusNode homeTab, notebookTab;
  final bool chats;
  final Widget? ask, leading;
  final VoidCallback? search, account;
  final bool searching, sidebar, nested;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tabs = Destination.visible(prefs, phone: d.mobile, chats: chats);
    final items = <GlassTabItem>[
      for (final dest in tabs)
        (
          title: dest.title(context.words),
          icon: dest.icon,
          open: () => select(dest),
          focus: !d.couch || nested
              ? null
              : switch (dest) {
                  Destination.home => homeTab,
                  Destination.notebook => notebookTab,
                  _ => null,
                },
        ),
      if (search case final open?)
        (
          title: context.words.appTabSearch,
          icon: Icons.search,
          open: open,
          focus: null,
        ),
    ];
    final index = searching
        ? items.length - 1
        : selected == null
        ? -1
        : tabs.indexOf(
            tabs.contains(selected) ? selected! : Destination.library,
          );
    if (sidebar) {
      final tone = Tones.of(context);
      return Column(
        mainAxisSize: MainAxisSize.min,
        spacing: 6,
        children: [
          for (final (i, item) in items.indexed)
            Semantics(
              selected: i == index,
              child: Press(
                item.title,
                item.open,
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 14,
                    vertical: 13,
                  ),
                  decoration: i == index
                      ? pane(fill: tone.surface(context))
                      : null,
                  child: Row(
                    spacing: 14,
                    children: [
                      NavigationMark(
                        item.icon,
                        i == index ? GlassSurface.selection(context) : tone.ink,
                        22,
                      ),
                      Expanded(
                        child: text(item.title, 17, bold: i == index, lines: 1),
                      ),
                    ],
                  ),
                ),
              ),
            ),
        ],
      );
    }
    if (ask == null && d.mobile && !d.short) {
      final bar = Material(
        type: MaterialType.transparency,
        child: PhoneTabs(
          tabs: [
            for (final dest in tabs)
              (
                title: dest.title(context.words),
                icon: dest.icon,
                open: () => select(dest),
                selected: !searching && dest == selected,
              ),
          ],
          search: search == null
              ? null
              : (
                  title: context.words.appTabSearch,
                  icon: Icons.search,
                  open: search!,
                  selected: searching,
                ),
          chosen: searching ? -1 : index,
          labels: prefs.enabled('labels'),
        ),
      );
      if (MediaQuery.disableAnimationsOf(context)) return bar;
      return Hero(
        tag: PrimaryBar,
        transitionOnUserGestures: true,
        createRectTween: (a, b) => RectTween(begin: a, end: b),
        child: bar,
      );
    }
    final bar = GlassTabs(
      tabs: items,
      leading: leading,
      index: index,
      phone: d.mobile,
      tv: d.couch,
      autofocus: !nested,
      labels: prefs.enabled('labels'),
    );
    if (ask == null) return bar;
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: d.tabletTools ? 8 : 0,
      children: [
        Flexible(child: bar),
        ask!,
      ],
    );
  }
}

class AccountBadge extends StatelessWidget {
  const AccountBadge(this.name, this.open, {this.unread, super.key});
  final String name;
  final VoidCallback open;
  final ValueListenable<int>? unread;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final size = d.couch
        ? 62.0
        : d.tabletTools
        ? 48.0
        : 44.0;
    final portrait = BesideGlass(AccountPortrait(name, size));
    Widget badge(int count) => Semantics(
      container: true,
      value: count > 0 ? context.words.accountBadgeNew(count) : null,
      child: Press(
        context.words.settingsAccount,
        open,
        count > 0
            ? Stack(
                clipBehavior: Clip.none,
                children: [
                  portrait,
                  const PositionedDirectional(
                    top: -1,
                    end: -1,
                    child: BesideGlass(_UnreadDot()),
                  ),
                ],
              )
            : portrait,
        beyond: d.couch ? const EdgeInsets.all(8) : EdgeInsets.zero,
      ),
    );
    return unread == null
        ? badge(0)
        : ValueListenableBuilder(
            valueListenable: unread!,
            builder: (_, count, _) => badge(count),
          );
  }
}

class _UnreadDot extends StatelessWidget {
  const _UnreadDot();
  @override
  Widget build(BuildContext context) => Container(
    width: 13,
    height: 13,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: unreadRed,
      border: Border.all(color: Tones.of(context).navigationCanvas, width: 2),
    ),
  );
}

class AccountPortrait extends StatelessWidget {
  const AccountPortrait(this.name, this.size, {this.tint = 0, super.key});
  static const tints = [
    (Color(0xffa9c3dd), Color(0xff405e82)),
    (Color(0xffb3cba4), Color(0xff47754b)),
    (Color(0xffd9b3c9), Color(0xff83476a)),
    (Color(0xffc3b8e2), Color(0xff5b4c91)),
    (Color(0xffa5d0cf), Color(0xff2f7072)),
    (Color(0xffdfb7a6), Color(0xff8c4b38)),
  ];
  final String name;
  final int tint;
  final double size;
  @override
  Widget build(BuildContext context) {
    final letter = name
        .trim()
        .split(RegExp(r'\s+'))
        .where((s) => s.isNotEmpty)
        .take(2)
        .map((s) => s.characters.first)
        .join();
    final tone = Tones.of(context);
    final (light, deep) = tints[tint % tints.length];
    return Container(
      width: size,
      height: size,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: tone == Tones.contrast
              ? [tone.canvas, tone.raised]
              : [light, deep],
        ),
        border: Border.all(color: Colors.white38),
      ),
      child: letter.isEmpty
          ? const WpGlyph(Icons.person_outline)
          : Text(
              letter.toUpperCase(),
              textScaler: TextScaler.noScaling,
              style: type(size * .38, weight: FontWeight.w700),
              maxLines: 1,
            ),
    );
  }
}
