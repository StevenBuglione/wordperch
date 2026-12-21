import 'dart:async';

import 'package:collection/collection.dart';
import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import 'catalog_index.dart';
import 'covers.dart';

enum _Shelf {
  books('Books', Icons.auto_stories_outlined),
  audio('Audiobooks', Icons.headphones),
  shows('Podcasts', Icons.podcasts);

  const _Shelf(this.label, this.icon);
  final String label;
  final IconData icon;
}

class LibraryPage extends StatefulWidget {
  const LibraryPage(this.d, {super.key, this.fresh = false});
  final Display d;
  final bool fresh;
  @override
  State<LibraryPage> createState() => _LibraryPageState();
}

class _LibraryPageState extends State<LibraryPage> {
  _Shelf shelf = _Shelf.books;
  int sort = 0;
  final grid = ScrollController();
  late final reset = context.read<AppNavigation>().resets[Branch.library]!;
  @override
  void initState() {
    super.initState();
    reset.addListener(_top);
  }

  @override
  void dispose() {
    reset.removeListener(_top);
    grid.dispose();
    super.dispose();
  }

  void _top() {
    if (grid.hasClients) {
      grid.animateTo(
        0,
        duration: const Duration(milliseconds: 260),
        curve: curve,
      );
    }
  }

  List<Hit> _items(CatalogIndex catalog) {
    final items = switch (shelf) {
      _Shelf.books => catalog.order.map(catalog.book).toList(),
      _Shelf.audio => [for (int i = 0; i < 3; i++) catalog.album(i)],
      _Shelf.shows => [for (int i = 3; i < 6; i++) catalog.album(i)],
    };
    String key(Hit h) => sort == 1
        ? h.title
        : h.recorded
        ? catalog.albums[h.id].byline
        : catalog.books[h.id].author;
    if (sort > 0) mergeSort(items, compare: (a, b) => key(a).compareTo(key(b)));
    return items;
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final items = _items(context.read<AppNavigation>().data.catalog);
    final title = widget.fresh
        ? 'Your books'
        : shelf == _Shelf.books
        ? 'Library'
        : shelf.label;
    return Padding(
      padding: EdgeInsets.fromLTRB(
        d.shelfInset,
        d.header + (d.short ? 0 : d.shelfGap * .52),
        d.shelfInset,
        d.mobile ? 0 : d.bottom,
      ),
      child: Column(
        children: [
          Row(
            children: [
              Expanded(child: text(title, d.titleSize, book: true, lines: 1)),
              if (!widget.fresh) ...[
                _SortButton(
                  d,
                  sort,
                  () => setState(() => sort = (sort + 1) % 3),
                ),
                circle(
                  'Library options',
                  Icons.more_horiz,
                  _menu,
                  flat: true,
                  size: d.couch ? 68 : 44,
                ),
              ],
            ],
          ),
          if (!d.short) gap(d.shelfGap * .52),
          Expanded(
            child: CoverGrid(
              d,
              items,
              key: PageStorageKey((shelf, sort)),
              controller: grid,
              onPick: (h) => openHit(context, h),
            ),
          ),
        ],
      ),
    );
  }

  void _menu() {
    final nav = context.read<AppNavigation>();
    unawaited(
      sheet(
        context,
        'Library',
        Column(
          children: [
            for (final s in _Shelf.values)
              option(
                context,
                s.label,
                s.icon,
                () => setState(() => shelf = s),
                selected: shelf == s,
              ),
            const Divider(),
            option(
              context,
              'Book explorer',
              Icons.explore_outlined,
              () => nav.go(Destination.sceneExplore, id: 0),
            ),
            option(
              context,
              'Series',
              Icons.library_books_outlined,
              () => nav.go(Destination.find, key: 'series'),
            ),
            option(
              context,
              'Genres & tags',
              Icons.list,
              () => nav.go(Destination.genre),
            ),
            option(
              context,
              'Scan a passage',
              Icons.document_scanner_outlined,
              () => nav.go(Destination.scan),
            ),
          ],
        ),
      ),
    );
  }
}

class _SortButton extends StatelessWidget {
  const _SortButton(this.d, this.index, this.run);
  final Display d;
  final int index;
  final VoidCallback run;
  @override
  Widget build(BuildContext context) {
    final order = ['Recent', 'Title', 'Author'][index];
    return Press(
      'Sort by $order',
      run,
      SizedBox(
        height: d.couch ? 68 : 46,
        child: Row(
          children: [
            WpGlyph(Icons.format_list_bulleted, size: d.meta, color: muted),
            gap(6),
            text(order, d.meta),
          ],
        ),
      ),
    );
  }
}
