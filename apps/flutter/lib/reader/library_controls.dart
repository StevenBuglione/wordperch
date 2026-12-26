import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import '../kit.dart';

import '../ui/glass_menu.dart';
import '../ui/menu_button.dart';
import '../ui/navigation_mark.dart';
import '../ui/top_row.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'phone_chrome.dart';

Map<String, String> libraryFilters(ReaderStrings w) => {
  'all': w.libraryFilterAll,
  'reading': w.libraryFilterReading,
  'unread': w.libraryFilterUnread,
  'finished': w.libraryFilterFinished,
  'listening': w.libraryFilterListening,
  'saved': w.libraryFilterSaved,
  'lists': w.libraryFilterLists,
  'shelves': w.libraryFilterShelves,
};

Map<String, String> _sorts(ReaderStrings w) => {
  'added': w.libraryRecentlyAdded,
  'title': w.librarySortTitle,
  'author': w.librarySortAuthor,
};

bool _sortable(String filter, Map<String, int?> counts) =>
    filter != 'lists' &&
    filter != 'shelves' &&
    (filter != 'saved' || (counts['saved'] ?? 0) > 1);

class LibraryArranger extends StatelessWidget {
  const LibraryArranger({
    required this.counts,
    required this.selected,
    required this.sort,
    required this.select,
    required this.order,
    super.key,
  });
  final Map<String, int?> counts;
  final String selected, sort;
  final ValueChanged<String> select, order;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return GlassSurface(
      child: GlassMenuButton<(bool, String)>(
        label: w.libraryMoreFilters,
        choose: (choice) => choice.$1 ? order(choice.$2) : select(choice.$2),
        items: [
          for (final MapEntry(:key, :value) in libraryFilters(w).entries)
            if (counts.containsKey(key))
              GlassMenuItem(
                (false, key),
                value,
                null,
                checked: selected == key,
                detail: counts[key]?.toString(),
              ),
          if (_sortable(selected, counts)) ...[
            null,
            for (final MapEntry(:key, :value) in _sorts(w).entries)
              GlassMenuItem((true, key), value, null, checked: sort == key),
          ],
        ],
        child: SizedBox.square(
          dimension: 44,
          child: Center(
            child: NavigationMark(Icons.sort, Tones.of(context).ink, 24),
          ),
        ),
      ),
    );
  }
}

class LibraryControls extends StatelessWidget {
  const LibraryControls({
    required this.counts,
    required this.selected,
    required this.sort,
    required this.select,
    required this.order,
    required this.group,
    this.opens = false,
    super.key,
  });
  final Map<String, int?> counts;
  final String selected, sort;
  final ValueChanged<String> select, order;
  final ValueChanged<GroupType> group;
  final bool opens;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final tv = d.couch;
    final phone = PhoneChrome.accountOf(context);
    final portrait = phone != null && !d.short;
    final sorts = _sorts(w);
    final sortTitle = sorts[sort]!;
    final showSort = !opens && _sortable(selected, counts);
    final narrow = d.mobile || MediaQuery.textScalerOf(context).scale(1) > 1.28;
    final names = libraryFilters(w);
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
      ValueChanged<String> apply, {
      String? value,
    }) {
      final button = GlassMenuButton<String>(
        label: label,
        choose: apply,
        width: tv ? 410 : 268,
        items: options,
        child: phone != null
            ? SizedBox(
                width: portrait
                    ? opens
                          ? 44
                          : 56
                    : 46,
                height: portrait ? 44 : 46,
                child: Center(
                  child: NavigationMark(icon, Tones.of(context).ink, 24),
                ),
              )
            : Container(
                height: tv ? 74 : 46,
                padding: EdgeInsets.symmetric(horizontal: tv ? 22 : 14),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 8,
                  children: [
                    WpGlyph(icon, size: tv ? 30 : 20),
                    if (value != null && !narrow) ...[
                      text(value, tv ? 27 : 15),
                      WpGlyph(Icons.keyboard_arrow_down, size: tv ? 24 : 16),
                    ],
                  ],
                ),
              ),
      );
      return phone == null ? GlassSurface(child: button) : button;
    }

    final filter = menu(
      w.libraryMoreFilters,
      portrait ? Icons.grid_view : Icons.more_horiz,
      [
        for (final e in names.entries)
          if (counts.containsKey(e.key))
            GlassMenuItem(
              e.key,
              e.value,
              null,
              checked: !opens && selected == e.key,
              detail: counts[e.key]?.toString(),
            ),
        if (!pinned) ...[
          null,
          GlassMenuItem(
            'series',
            w.librarySeries,
            phone == null ? Icons.auto_awesome_motion_outlined : null,
          ),
          GlassMenuItem(
            'author',
            w.libraryAuthors,
            phone == null ? Icons.history_edu_outlined : null,
          ),
        ],
      ],
      choose,
    );
    final sortButton = menu(
      w.librarySortBy(sortTitle),
      Icons.sort,
      [
        for (final e in sorts.entries)
          GlassMenuItem(e.key, e.value, null, checked: e.key == sort),
      ],
      order,
      value: sortTitle,
    );
    if (portrait) {
      return TopRow(
        selected == 'all' ? w.libraryLibrary : names[selected]!,
        gap: 12,
        trailing: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 12,
          children: [
            GlassSurface(
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [filter, if (showSort) sortButton],
              ),
            ),
            phone,
          ],
        ),
      );
    }
    return Row(
      spacing: tv ? 18 : 6,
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
                        phone: PhoneText.title,
                      ),
              ),
            ),
          ),
        ),
        if (phone != null) ...[
          GlassSurface(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [if (showSort) sortButton, filter],
            ),
          ),
          phone,
        ] else ...[
          if (showSort) sortButton,
          filter,
        ],
      ],
    );
  }
}
