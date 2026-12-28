import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../domain/search_completions.dart';
import '../../../ui/couch/grid.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../rereads.dart';
import '../../shelves.dart';
import 'covers.dart';
import 'hold_menu.dart';
import 'look.dart';
import 'poster.dart';
import 'search_chips.dart';

class CouchStart extends StatefulWidget {
  const CouchStart(
    this.session,
    this.open, {
    required this.recent,
    required this.search,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final List<String> recent;
  final ValueChanged<String> search;

  @override
  State<CouchStart> createState() => _CouchStartState();
}

class _CouchStartState extends State<CouchStart> with Rereads<CouchStart> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => unawaited(_load());

  static const _edge = 72.0, _columns = 4, _most = 8;
  List<CatalogBook> _reading = const [], _added = const [];

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<List<CatalogBook>> _opened() async {
    final catalog = widget.session.catalog;
    try {
      return (await catalog.page(status: 'reading', sort: 'opened')).books;
    } on ApiFailure catch (_) {
      return (await catalog.page(status: 'reading')).books;
    }
  }

  Future<List<CatalogBook>> _quietly(Future<List<CatalogBook>> books) async {
    try {
      return await books;
    } on Object catch (_) {
      return const [];
    }
  }

  Future<void> _load() async {
    final (reading, added) = await (
      _quietly(_opened()),
      _quietly(widget.session.catalog.page().then((page) => page.books)),
    ).wait;
    if (!mounted || reading.isEmpty && added.isEmpty) return;
    final begun = reading.take(_columns).toList();
    final ids = {for (final book in begun) book.id};
    setState(() {
      _reading = begun;
      _added = [
        for (final book in added)
          if (!ids.contains(book.id)) book,
      ].take(_most).toList();
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final recent = widget.recent;
    return CouchScroll([
      SliverToBoxAdapter(
        child: SizedBox(height: MediaQuery.paddingOf(context).top + 130),
      ),
      if (recent.isNotEmpty)
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.only(left: _edge, bottom: 44),
            child: SearchChips([
              for (final term in recent) SearchCompletion('', term, ''),
            ], widget.search),
          ),
        ),
      ..._shelf(
        'search-reading',
        words.libraryContinueReadingHeading,
        _reading,
      ),
      if (_reading.isNotEmpty && _added.isNotEmpty)
        const SliverToBoxAdapter(child: SizedBox(height: 56)),
      ..._shelf('search-added', words.libraryRecentlyAddedHeading, _added),
    ]);
  }

  List<Widget> _shelf(String memory, String title, List<CatalogBook> books) => [
    if (books.isNotEmpty) ...[
      SliverToBoxAdapter(child: CouchHeading(title, edge: _edge)),
      SliverLayoutBuilder(
        builder: (context, box) {
          final width = CouchGrid.cellWidth(
            box.crossAxisExtent,
            _columns,
            space: CouchSize.space,
            edge: _edge,
          );
          return CouchGrid(
            memory: memory,
            count: books.length,
            id: (i) => books[i].id,
            columns: _columns,
            space: CouchSize.space,
            edge: _edge,
            height: width / Poster.shape,
            name: (i) => bookName(context, books[i], CoverWords.author),
            open: (i) => widget.open(books[i]),
            hold: (cell, i) => unawaited(
              showHoldMenu(cell, widget.session, books[i], widget.open),
            ),
            cell: (context, i) =>
                Poster(widget.session, CoverRef.of(books[i]), width),
          );
        },
      ),
    ],
  ];
}
