import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/navigation_mark.dart';
import '../../ui/wp_glyph.dart';
import '../destinations.dart';
import '../i18n/language.dart';
import '../primary_bar.dart';
import 'room.dart';

class WideTabs extends StatelessWidget {
  const WideTabs(this.nav, {required this.foldable, super.key});
  final PrimaryBar nav;
  final bool foldable;

  static const height = 48.0;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tabs = Destination.visible(nav.prefs, phone: true, chats: nav.chats);
    return GlassSurface(
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.35,
        child: SizedBox(
          height: height,
          child: Padding(
            padding: const EdgeInsets.all(4),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (foldable)
                  _Tab(
                    words.settingsNavigation,
                    () => wideMenu.value = true,
                    mark: Icons.view_sidebar_outlined,
                  ),
                for (final tab in tabs)
                  _Tab(
                    tab.title(words),
                    () => nav.select(tab),
                    chosen: !nav.searching && tab == nav.selected,
                  ),
                if (nav.search case final find?)
                  _Tab(
                    words.appTabSearch,
                    find,
                    mark: Icons.search,
                    chosen: nav.searching,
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
    final snug = MediaQuery.sizeOf(context).width < 760;
    return Semantics(
      selected: chosen,
      child: Press(
        title,
        open,
        Container(
          height: double.infinity,
          padding: EdgeInsets.symmetric(
            horizontal: snug ? 11 : (mark == null ? 17 : 13),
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
    this.own = const [],
    super.key,
  });
  final PrimaryBar nav;
  final String name;
  final List<Widget> own;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tabs = Destination.visible(nav.prefs, phone: true, chats: nav.chats);
    Widget door(Destination tab, {bool under = false}) => WideMenuRow(
      tab.title(words),
      () => nav.select(tab),
      icon: tab.icon,
      under: under,
      chosen: !nav.searching && tab == nav.selected,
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
                words.settingsNavigation,
                Icons.view_sidebar_outlined,
                () => wideMenu.value = false,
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
                      chosen: nav.searching,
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
                  if (own.isNotEmpty) ...[
                    Padding(
                      padding: const EdgeInsetsDirectional.fromSTEB(
                        12,
                        26,
                        12,
                        6,
                      ),
                      child: text(
                        words.libraryCollections,
                        PhoneText.note.size,
                        weight: FontWeight.w600,
                        color: Tones.of(context).secondary,
                      ),
                    ),
                    ...own,
                  ],
                ],
              ),
            ),
            Press(
              words.settingsAccount,
              () => nav.account?.call(),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 7),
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
                      ),
                    ),
                  ],
                ),
              ),
              radius: UiCorner.card,
              grow: false,
            ),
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
          padding: EdgeInsetsDirectional.only(
            start: under || icon == null ? 47 - (icon == null ? 35 : 0) : 12,
            end: 12,
          ),
          decoration: BoxDecoration(
            color: chosen ? tone.ink.withValues(alpha: .12) : null,
            borderRadius: BorderRadius.circular(14),
          ),
          child: Row(
            spacing: 13,
            children: [
              if (icon case final mark? when !under)
                NavigationMark(mark, chosen ? blue : tone.ink, 22),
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
