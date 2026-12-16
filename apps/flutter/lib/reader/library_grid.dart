import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';
import 'shelves.dart';

class LibraryGrid extends StatefulWidget {
  const LibraryGrid(
    this.session,
    this.open, {
    super.key,
    this.autofocus = false,
  });
  final LibrarySession session;
  final BookAction open;
  final bool autofocus;
  @override
  State<LibraryGrid> createState() => _LibraryGrid();
}

class _LibraryGrid extends State<LibraryGrid> {
  final search = TextEditingController();
  final scroll = ScrollController();
  String status = 'all', sort = 'added';
  final books = <CatalogBook>[];
  String? cursor;
  int generation = 0;
  bool loading = false;
  Object? problem;
  Timer? timer;
  @override
  void initState() {
    super.initState();
    widget.session.addListener(reset);
    scroll.addListener(more);
    load();
  }

  @override
  void dispose() {
    widget.session.removeListener(reset);
    timer?.cancel();
    search.dispose();
    scroll.dispose();
    super.dispose();
  }

  void more() {
    if (!loading &&
        problem == null &&
        cursor != null &&
        scroll.position.extentAfter < 600) {
      load();
    }
  }

  void reset() {
    generation++;
    cursor = null;
    books.clear();
    problem = null;
    if (scroll.hasClients) scroll.jumpTo(0);
    load();
  }

  Future<void> load() async {
    final version = generation;
    setState(() {
      loading = true;
      problem = null;
    });
    try {
      final page = await widget.session.catalog.page(
        cursor: cursor,
        query: search.text,
        status: status,
        sort: sort,
      );
      if (!mounted || generation != version) return;
      books.addAll(page.books);
      cursor = page.cursor;
    } catch (e) {
      if (version == generation) problem = e;
    } finally {
      if (mounted && version == generation) setState(() => loading = false);
    }
  }

  Widget menu(
    String label,
    IconData icon,
    Map<String, String> entries,
    String selected,
    ValueChanged<String> choose,
  ) => PopupMenuButton<String>(
    tooltip: label,
    icon: Icon(icon, color: selected == entries.keys.first ? white : gold),
    initialValue: selected,
    onSelected: (s) {
      choose(s);
      reset();
    },
    itemBuilder: (_) => [
      for (final e in entries.entries)
        CheckedPopupMenuItem(
          value: e.key,
          checked: e.key == selected,
          child: Text(e.value),
        ),
    ],
  );
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final columns = math.max(
      2,
      ((d.w - d.inset * 2) /
              (d.couch
                  ? 216
                  : d.mobile
                  ? 130
                  : 160))
          .floor(),
    );
    final h = (d.w - 2 * d.inset - (columns - 1) * 18) / columns / .675;
    return CustomScrollView(
      controller: scroll,
      slivers: [
        SliverPadding(
          padding: EdgeInsets.fromLTRB(d.inset, 18, d.inset, 22),
          sliver: SliverToBoxAdapter(
            child: Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: search,
                    autofocus: widget.autofocus,
                    onChanged: (_) {
                      timer?.cancel();
                      timer = Timer(const Duration(milliseconds: 240), reset);
                    },
                    textInputAction: TextInputAction.search,
                    onSubmitted: (_) {
                      timer?.cancel();
                      reset();
                    },
                    decoration: const InputDecoration(
                      prefixIcon: Icon(Icons.search),
                      hintText: 'Search your library',
                    ),
                  ),
                ),
                gap(8),
                menu(
                  'Reading status',
                  Icons.tune,
                  {
                    'all': 'All books',
                    'reading': 'Reading',
                    'unread': 'Unread',
                    'finished': 'Finished',
                  },
                  status,
                  (s) => status = s,
                ),
                menu(
                  'Sort books',
                  Icons.sort,
                  {
                    'added': 'Recently added',
                    'title': 'Title',
                    'author': 'Author',
                  },
                  sort,
                  (s) => sort = s,
                ),
              ],
            ),
          ),
        ),
        SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: d.inset),
          sliver: SliverGrid.builder(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: columns,
              mainAxisSpacing: 23,
              crossAxisSpacing: 18,
              mainAxisExtent: h,
            ),
            itemCount: books.length,
            itemBuilder: (c, i) {
              final b = books[i];
              return Press(
                b.title,
                () => widget.open(b),
                BookCover(widget.session, b, h),
                radius: 9,
              );
            },
          ),
        ),
        SliverToBoxAdapter(
          child: Center(
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: loading
                  ? const CircularProgressIndicator.adaptive()
                  : problem != null
                  ? Notice(humanError(problem!), retry: load)
                  : books.isEmpty
                  ? const Notice('No books found.')
                  : cursor != null
                  ? action('Show more', Icons.expand_more, load)
                  : const SizedBox.shrink(),
            ),
          ),
        ),
      ],
    );
  }
}
