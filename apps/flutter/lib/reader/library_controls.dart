import '../ui/browse_layout.dart';
import 'device_style.dart';
import '../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../data/browse.dart';
import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';

class LibraryControls extends StatelessWidget {
  const LibraryControls({
    required this.counts,
    required this.selected,
    required this.sort,
    required this.select,
    required this.order,
    required this.search,
    required this.group,
    super.key,
  });
  final Map<String, int?> counts;
  final String selected, sort;
  final ValueChanged<String> select, order;
  final ValueChanged<GroupType> group;
  final VoidCallback search;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final tv = d.couch;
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
          padding: EdgeInsets.symmetric(horizontal: tv ? 26 : 14),
          height: tv ? 74 : 46,
          decoration: pane(fill: Tones.of(context).ink.withValues(alpha: .055)),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 8,
            children: [
              WpGlyph(Icons.format_list_bulleted, size: tv ? 28 : 18),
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
    final searchButton = action(
      w.appTabSearch,
      Icons.search,
      search,
      only: d.mobile || d.narrow || narrow,
      tv: tv,
      size: tv
          ? 74
          : d.mobile
          ? 50
          : 46,
    );
    Widget groupButton(GroupType type) {
      final label = type == GroupType.author
          ? w.libraryAuthors
          : w.librarySeries;
      return Press(
        label,
        () => group(type),
        SizedBox(
          height: 44,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              text(label, tv ? 24 : 17, bold: true, color: muted),
              const WpGlyph(Icons.chevron_right, size: 16),
            ],
          ),
        ),
      );
    }

    final names = {
      'all': w.libraryFilterAll,
      'reading': w.libraryFilterReading,
      'unread': w.libraryFilterUnread,
      'finished': w.libraryFilterFinished,
      'saved': w.libraryFilterSaved,
      'lists': w.libraryFilterLists,
      'shelves': w.libraryFilterShelves,
    };
    final filters = _Filters(
      selected: selected,
      select: select,
      items: [
        for (final e in names.entries)
          if (counts.containsKey(e.key)) (e.key, e.value, counts[e.key]),
      ],
    );
    final groups = [
      groupButton(GroupType.series),
      groupButton(GroupType.author),
    ];
    if (!d.mobile) {
      final pinned =
          StyleScope.of(
            context,
          )?.settings.chrome.enabled('libraryTabs', fallback: false) ??
          false;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (!pinned)
            Wrap(
              spacing: d.couch ? 32 : 22,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                text(w.libraryLibrary, d.titleSize, book: true),
                ...groups,
              ],
            ),
          Row(
            spacing: tv ? 20 : 12,
            children: [
              Expanded(child: filters),
              searchButton,
              if (showSort) sortButton,
            ],
          ),
        ],
      );
    }
    final inline = d.short && d.w > 760 && !narrow;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: Align(
                alignment: Alignment.centerLeft,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Semantics(
                    header: true,
                    child: text(w.libraryLibrary, d.titleSize, book: true),
                  ),
                ),
              ),
            ),
            if (inline) ...[...groups, gap(8)],
            gap(10),
            searchButton,
            if (showSort) ...[gap(8), sortButton],
          ],
        ),
        if (!inline) ...[
          gap(6),
          Wrap(
            spacing: d.w < 395 ? 14 : 22,
            children: [
              Press(
                w.libraryBooks,
                () => select('all'),
                SizedBox(
                  height: 44,
                  child: Center(
                    widthFactor: 1,
                    child: text(w.libraryBooks, 18, bold: true),
                  ),
                ),
              ),
              ...groups,
            ],
          ),
          gap(10),
        ],
        filters,
      ],
    );
  }
}

class _Filters extends StatefulWidget {
  const _Filters({
    required this.items,
    required this.selected,
    required this.select,
  });
  final List<(String, String, int?)> items;
  final String selected;
  final ValueChanged<String> select;
  @override
  State<_Filters> createState() => _FilterState();
}

class _FilterState extends State<_Filters> {
  final scroll = ScrollController();
  bool next = false;
  @override
  void initState() {
    super.initState();
    scroll.addListener(refresh);
  }

  void refresh() {
    if (!mounted ||
        !scroll.hasClients ||
        !scroll.position.hasContentDimensions) {
      return;
    }
    final forward = scroll.position.extentAfter > 1;
    if (forward != next) setState(() => next = forward);
  }

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final tones = Tones.of(context);
    return Row(
      children: [
        Expanded(
          child: NotificationListener<ScrollMetricsNotification>(
            onNotification: (_) {
              WidgetsBinding.instance.addPostFrameCallback((_) => refresh());
              return false;
            },
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              controller: scroll,
              child: Row(
                spacing: tv ? 12 : 8,
                children: [
                  for (final (id, name, count) in widget.items)
                    Semantics(
                      selected: widget.selected == id,
                      child: Press(
                        name,
                        () => widget.select(id),
                        Container(
                          constraints: BoxConstraints(minHeight: tv ? 68 : 44),
                          alignment: Alignment.center,
                          child: Container(
                            padding: EdgeInsets.symmetric(
                              horizontal: tv ? 24 : 14,
                              vertical: tv ? 14 : 7,
                            ),
                            decoration: widget.selected == id
                                ? pane(fill: tones.ink.withValues(alpha: .12))
                                : null,
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              spacing: 6,
                              children: [
                                text(
                                  name,
                                  tv ? 26 : 15,
                                  bold: widget.selected == id,
                                  color: widget.selected == id
                                      ? tones.ink
                                      : tones.secondary,
                                ),
                                if (count != null)
                                  text('$count', tv ? 24 : 14, color: muted),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
        if (d.mobile && !d.short && next) ...[
          gap(8),
          circle(context.words.libraryMoreFilters, Icons.chevron_right, () {
            final target = (scroll.offset + 230).clamp(
              0.0,
              scroll.position.maxScrollExtent,
            );
            final duration = motion(context, 240);
            if (duration == Duration.zero) {
              scroll.jumpTo(target);
            } else {
              scroll.animateTo(target, duration: duration, curve: curve);
            }
          }, size: 50),
        ],
      ],
    );
  }
}
