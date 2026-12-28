import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/navigation_mark.dart';
import '../../ui/top_middle.dart';
import '../../ui/wp_glyph.dart';
import '../destinations.dart';
import '../i18n/language.dart';
import '../navigation.dart';
import '../primary_bar.dart';
import '../settings/phone_rows.dart';
import 'beside.dart';
import 'room.dart';

class WideTabs extends StatelessWidget {
  const WideTabs(this.nav, {required this.foldable, super.key});
  final PrimaryBar nav;
  final bool foldable;

  static const height = 48.0;
  static const _most = 1.35, _narrow = 820.0;
  static const _tools = 142.0 + TopMiddle.apart;
  static const _talk = 250.0;

  static bool settled(BuildContext context) =>
      switch (ModalRoute.of(context)?.settings.arguments) {
        ReaderLocation(:final key) => ReaderNavigation.settled(key),
        _ => false,
      };

  static double _pad(BuildContext context, {required bool mark}) =>
      MediaQuery.sizeOf(context).width < _narrow ? 11 : (mark ? 13 : 17);

  static double _long(
    String words,
    double size,
    TextScaler scale, {
    FontWeight weight = FontWeight.w600,
    double tracking = -.3,
  }) {
    final painter = TextPainter(
      text: TextSpan(
        text: words,
        style: type(size, optical: true, weight: weight, tracking: tracking),
      ),
      textScaler: scale,
      textDirection: TextDirection.ltr,
    )..layout();
    final width = painter.width;
    painter.dispose();
    return width;
  }

  static ({double bar, bool crowded}) measure(
    BuildContext context,
    PrimaryBar nav, {
    required bool foldable,
  }) {
    final words = context.words;
    final width = MediaQuery.sizeOf(context).width;
    final scale = MediaQuery.textScalerOf(context);
    final names = [
      for (final tab in Destination.visible(
        nav.prefs,
        phone: true,
        chats: nav.chats,
      ))
        tab.title(words),
    ];
    final held = scale.clamp(maxScaleFactor: _most);
    final marks = (foldable ? 1 : 0) + (nav.search == null ? 0 : 1);
    var bar = 8 + marks * (21 + 2 * _pad(context, mark: true));
    final own = switch (nav.selected) {
      Destination.ask => _talk * .94,
      Destination.notebook when !ListBeside.fits(context) => _talk * .94,
      _ => _tools,
    };
    var title = 0.0;
    for (final name in names) {
      bar +=
          _long(name, PhoneText.body.size, held) +
          2 * _pad(context, mark: false);
      title = math.max(
        title,
        _long(name, 34, scale, weight: FontWeight.w700, tracking: -.95),
      );
    }
    return (
      bar: bar,
      crowded:
          (width - bar) / 2 - WideRoom.side(width) < math.max(own, title * .94),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final away = settled(context);
    final tabs = Destination.visible(nav.prefs, phone: true, chats: nav.chats);
    return GlassSurface(
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: _most,
        child: SizedBox(
          height: height,
          child: Padding(
            padding: const EdgeInsets.all(4),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (foldable)
                  _Tab(
                    words.wideMenuShow,
                    () => foldMenu(context),
                    mark: Icons.view_sidebar_outlined,
                  ),
                for (final tab in tabs)
                  _Tab(
                    tab.title(words),
                    () => nav.select(tab),
                    chosen: !away && !nav.searching && tab == nav.selected,
                  ),
                if (nav.search case final find?)
                  _Tab(
                    words.appTabSearch,
                    find,
                    mark: Icons.search,
                    chosen: !away && nav.searching,
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Tab extends StatelessWidget {
  const _Tab(this.title, this.open, {this.mark, this.chosen = false});
  final String title;
  final VoidCallback open;
  final IconData? mark;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final color = chosen ? GlassSurface.selection(context) : tone.ink;
    return Semantics(
      selected: chosen,
      child: Press(
        title,
        open,
        Container(
          height: double.infinity,
          padding: EdgeInsets.symmetric(
            horizontal: WideTabs._pad(context, mark: mark != null),
          ),
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: chosen ? tone.ink.withValues(alpha: .12) : null,
            borderRadius: BorderRadius.circular(WideTabs.height),
          ),
          child: switch (mark) {
            final icon? => WpGlyph(icon, size: 21, color: color),
            null => text(
              title,
              PhoneText.body.size,
              lines: 1,
              tracking: -.3,
              weight: chosen ? FontWeight.w600 : FontWeight.w500,
              color: color,
            ),
          },
        ),
        grow: false,
      ),
    );
  }
}

class WideMenu extends StatelessWidget {
  const WideMenu(
    this.nav, {
    required this.name,
    required this.unread,
    super.key,
  });
  final PrimaryBar nav;
  final String name;
  final ValueListenable<int> unread;

  Widget _profile(BuildContext context, bool away) {
    final words = context.words, tones = Tones.of(context);
    return ValueListenableBuilder(
      valueListenable: unread,
      builder: (context, count, _) => Semantics(
        container: true,
        value: count > 0 ? words.accountBadgeNew(count) : null,
        child: Press(
          words.settingsAccount,
          () => nav.account?.call(),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 7),
            decoration: BoxDecoration(
              color: away ? tones.ink.withValues(alpha: .12) : null,
              borderRadius: BorderRadius.circular(UiCorner.card),
            ),
            child: Row(
              spacing: 11,
              children: [
                AccountPortrait(name, 32),
                Expanded(
                  child: text(
                    name,
                    PhoneText.body.size,
                    lines: 1,
                    tracking: -.3,
                    weight: away ? FontWeight.w600 : null,
                    color: away ? GlassSurface.selection(context) : tones.ink,
                  ),
                ),
                if (count > 0) UnreadCount(unread),
              ],
            ),
          ),
          radius: UiCorner.card,
          grow: false,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final away = WideTabs.settled(context);
    final tabs = Destination.visible(nav.prefs, phone: true, chats: nav.chats);
    Widget door(Destination tab, {bool under = false}) => WideMenuRow(
      tab.title(words),
      () => nav.select(tab),
      icon: tab.icon,
      under: under,
      chosen: !away && !nav.searching && tab == nav.selected,
    );
    return GlassSurface(
      radius: UiCorner.menu,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(10, 10, 10, 10),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Align(
              alignment: AlignmentDirectional.centerEnd,
              child: circle(
                words.wideMenuHide,
                Icons.view_sidebar_outlined,
                () => foldMenu(context),
                flat: true,
              ),
            ),
            Expanded(
              child: ListView(
                primary: false,
                padding: const EdgeInsets.only(top: 6),
                children: [
                  if (nav.search case final find?)
                    WideMenuRow(
                      words.appTabSearch,
                      find,
                      icon: Icons.search,
                      chosen: !away && nav.searching,
                    ),
                  for (final tab in tabs) ...[
                    door(tab),
                    if (tab == Destination.library)
                      for (final part in [
                        Destination.series,
                        Destination.authors,
                      ])
                        door(part, under: true),
                  ],
                ],
              ),
            ),
            _profile(context, away),
          ],
        ),
      ),
    );
  }
}

class WideMenuRow extends StatelessWidget {
  const WideMenuRow(
    this.title,
    this.open, {
    this.icon,
    this.under = false,
    this.chosen = false,
    super.key,
  });
  final String title;
  final VoidCallback open;
  final IconData? icon;
  final bool chosen, under;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final blue = GlassSurface.selection(context);
    return Semantics(
      selected: chosen,
      child: Press(
        title,
        open,
        Container(
          constraints: BoxConstraints(minHeight: under ? 40 : 44),
          padding: EdgeInsetsDirectional.only(start: under ? 28 : 12, end: 12),
          decoration: BoxDecoration(
            color: chosen ? tone.ink.withValues(alpha: .12) : null,
            borderRadius: BorderRadius.circular(14),
          ),
          child: Row(
            spacing: 13,
            children: [
              if (icon case final mark?)
                NavigationMark(
                  mark,
                  chosen
                      ? blue
                      : under
                      ? tone.coverCaption
                      : tone.ink,
                  under ? 20 : 22,
                ),
              Expanded(
                child: text(
                  title,
                  under ? PhoneText.second.size + 1 : PhoneText.body.size,
                  lines: 1,
                  tracking: -.3,
                  weight: chosen ? FontWeight.w600 : null,
                  color: chosen
                      ? blue
                      : under
                      ? tone.coverCaption
                      : tone.ink,
                ),
              ),
            ],
          ),
        ),
        radius: 14,
        grow: false,
      ),
    );
  }
}
