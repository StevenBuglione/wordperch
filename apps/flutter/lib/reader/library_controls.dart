import 'package:flutter/material.dart';

import '../data/browse.dart';
import '../kit.dart';

import '../ui/glass_menu.dart';
import '../ui/menu_button.dart';
import '../ui/navigation_mark.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'phone_chrome.dart';

class LibraryControls extends StatelessWidget {
  const LibraryControls({
    required this.counts,
    required this.selected,
    required this.sort,
    required this.select,
    required this.order,
    required this.group,
    super.key,
  });
  final Map<String, int?> counts;
  final String selected, sort;
  final ValueChanged<String> select, order;
  final ValueChanged<GroupType> group;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final tv = d.couch;
    final phone = PhoneChrome.accountOf(context);
    final portrait = phone != null && !d.short;
    final sorts = {
      'added': w.libraryRecentlyAdded,
      'title': w.librarySortTitle,
      'author': w.librarySortAuthor,
    };
    final sortTitle = sorts[sort]!;
    final showSort =
        selected != 'lists' &&
        selected != 'shelves' &&
        (selected != 'saved' || (counts['saved'] ?? 0) > 1);
    final narrow = d.mobile || MediaQuery.textScalerOf(context).scale(1) > 1.28;
    final sortButton = PopupMenuButton<String>(
      tooltip: w.librarySortBy(sortTitle),
      onSelected: order,
      itemBuilder: (_) => [
        for (final e in sorts.entries)
          CheckedPopupMenuItem(
            value: e.key,
            checked: e.key == sort,
            child: Text(e.value),
          ),
      ],
      borderRadius: BorderRadius.circular(22),
      child: ExcludeSemantics(
        child: Container(
          padding: EdgeInsets.symmetric(
            horizontal: tv
                ? 26
                : portrait
                ? 16
                : 14,
          ),
          height: tv
              ? 74
              : portrait
              ? 44
              : 46,
          decoration: phone != null
              ? null
              : pane(fill: Tones.of(context).ink.withValues(alpha: .055)),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8,
            children: [
              if (portrait)
                NavigationMark(Icons.sort, Tones.of(context).ink, 24)
              else
                WpGlyph(Icons.sort, size: tv ? 28 : 18),
              if (!narrow) ...[
                text(
                  sortTitle,
                  tv
                      ? 27
                      : d.mobile
                      ? 16
                      : 14,
                ),
                WpGlyph(Icons.keyboard_arrow_down, size: tv ? 24 : 16),
              ],
            ],
          ),
        ),
      ),
    );
    final names = {
      'all': w.libraryFilterAll,
      'reading': w.libraryFilterReading,
      'unread': w.libraryFilterUnread,
      'finished': w.libraryFilterFinished,
      'saved': w.libraryFilterSaved,
      'lists': w.libraryFilterLists,
      'shelves': w.libraryFilterShelves,
    };
    final pinned =
        !d.mobile &&
        (StyleScope.of(
              context,
            )?.settings.chrome.enabled('libraryTabs', fallback: false) ??
            false);
    void choose(String value) {
      switch (value) {
        case 'series':
          group(GroupType.series);
        case 'author':
          group(GroupType.author);
        default:
          select(value);
      }
    }

    Widget menu(
      String label,
      IconData icon,
      List<GlassMenuItem<String>?> options,
      ValueChanged<String> apply,
    ) => SizedBox(
      width: portrait ? 56 : 46,
      height: portrait ? 44 : 46,
      child: GlassMenuButton<String>(
        label: label,
        choose: apply,
        items: options,
        child: Center(child: NavigationMark(icon, Tones.of(context).ink, 24)),
      ),
    );
    final phoneFilter = menu(w.libraryMoreFilters, Icons.grid_view, [
      for (final e in names.entries)
        if (counts.containsKey(e.key))
          GlassMenuItem(
            e.key,
            e.value,
            null,
            checked: selected == e.key,
            detail: counts[e.key]?.toString(),
          ),
      if (!pinned) ...[
        null,
        GlassMenuItem(
          'series',
          w.librarySeries,
          Icons.collections_bookmark_outlined,
        ),
        GlassMenuItem('author', w.libraryAuthors, Icons.person_outline),
      ],
    ], choose);
    final phoneSort = menu(w.librarySortBy(sortTitle), Icons.sort, [
      for (final e in sorts.entries)
        GlassMenuItem(e.key, e.value, null, checked: e.key == sort),
    ], order);
    final filter = PopupMenuButton<String>(
      tooltip: w.libraryMoreFilters,
      icon: portrait
          ? NavigationMark(Icons.grid_view, Tones.of(context).ink, 24)
          : WpGlyph(Icons.more_horiz, size: tv ? 34 : 23),
      padding: EdgeInsets.zero,
      constraints: BoxConstraints(
        minWidth: tv ? 330 : 224,
        maxWidth: tv ? 440 : 320,
      ),
      borderRadius: BorderRadius.circular(20),
      onSelected: choose,
      itemBuilder: (_) => [
        for (final e in names.entries)
          if (counts.containsKey(e.key))
            PopupMenuItem(
              value: e.key,
              height: tv ? 72 : 48,
              child: Semantics(
                selected: e.key == selected,
                child: Row(
                  spacing: 12,
                  children: [
                    Expanded(child: Text(e.value)),
                    if (counts[e.key] case final count?)
                      ExcludeSemantics(
                        child: text('$count', tv ? 23 : 14, color: muted),
                      ),
                    if (selected == e.key) const WpGlyph(Icons.check, size: 18),
                  ],
                ),
              ),
            ),
        if (!pinned) ...[
          const PopupMenuDivider(),
          PopupMenuItem(
            value: 'series',
            height: tv ? 72 : 48,
            child: Text(w.librarySeries),
          ),
          PopupMenuItem(
            value: 'author',
            height: tv ? 72 : 48,
            child: Text(w.libraryAuthors),
          ),
        ],
      ],
    );
    return Row(
      spacing: tv
          ? 18
          : portrait
          ? 12
          : 6,
      children: [
        Expanded(
          child: Align(
            alignment: Alignment.centerLeft,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Semantics(
                header: true,
                child: d.mobile
                    ? PhoneTitle(
                        selected == 'all' ? w.libraryLibrary : names[selected]!,
                        landscape: d.short,
                      )
                    : text(
                        selected == 'all' ? w.libraryLibrary : names[selected]!,
                        tv ? 44 : 32,
                        tracking: -1,
                        bold: true,
                      ),
              ),
            ),
          ),
        ),
        if (phone != null) ...[
          GlassSurface(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (portrait) phoneFilter,
                if (showSort) phoneSort,
                if (!portrait) phoneFilter,
              ],
            ),
          ),
          phone,
        ] else ...[
          if (showSort) sortButton,
          SizedBox.square(dimension: tv ? 74 : 46, child: filter),
        ],
      ],
    );
  }
}
