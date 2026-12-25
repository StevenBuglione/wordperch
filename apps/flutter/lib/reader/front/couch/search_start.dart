import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../domain/search_completions.dart';
import '../../../ui/couch/grid.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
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

class _CouchStartState extends State<CouchStart> {
  static const _edge = 72.0, _columns = 4, _most = 8;
  List<CatalogBook> _books = const [];
  bool _reading = true;

  @override
  void initState() {
    super.initState();
    widget.session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    widget.session.removeListener(_load);
    super.dispose();
  }

  Future<List<CatalogBook>> _opened() async {
    final catalog = widget.session.catalog;
    try {
      return (await catalog.page(status: 'reading', sort: 'opened')).books;
    } on ApiFailure catch (_) {
      return (await catalog.page(status: 'reading')).books;
    }
  }

  Future<void> _load() async {
    try {
      final reading = await _opened();
      final books = reading.isEmpty
          ? (await widget.session.catalog.page()).books
          : reading;
      if (!mounted) return;
      setState(() {
        _reading = reading.isNotEmpty;
        _books = books.take(_most).toList();
      });
    } on Object catch (_) {}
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
      if (_books.isNotEmpty) ...[
        SliverToBoxAdapter(
          child: CouchHeading(
            _reading
                ? words.libraryContinueReadingHeading
                : words.libraryRecentlyAddedHeading,
            edge: _edge,
          ),
        ),
        SliverLayoutBuilder(
          builder: (context, box) {
            final width = CouchGrid.cellWidth(
              box.crossAxisExtent,
              _columns,
              space: CouchSize.space,
              edge: _edge,
            );
            return CouchGrid(
              memory: 'search-start',
              count: _books.length,
              columns: _columns,
              space: CouchSize.space,
              edge: _edge,
              height: width / Poster.shape,
              name: (i) => bookName(context, _books[i], CoverWords.author),
              open: (i) => widget.open(_books[i]),
              hold: (cell, i) => unawaited(
                showHoldMenu(cell, widget.session, _books[i], widget.open),
              ),
              cell: (context, i) =>
                  Poster(widget.session, CoverRef.of(_books[i]), width),
            );
          },
        ),
      ],
    ]);
  }
}
