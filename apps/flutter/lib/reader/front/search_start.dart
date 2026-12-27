import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/arrival.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/recent_finds.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/glass_menu.dart';
import '../../ui/whole_words.dart';
import '../collection_page.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import '../looks_again.dart';
import '../rereads.dart';
import '../shelves.dart';
import '../wide/parts.dart';
import 'book_shelf.dart';
import 'cover_faces.dart';
import 'empty_shelf.dart';
import 'home_sections.dart';
import 'library_shelf.dart';
import 'parts.dart';
import 'seated_cover.dart';

class SearchStart extends StatefulWidget {
  const SearchStart(
    this.session,
    this.open, {
    required this.finds,
    required this.visit,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final RecentFinds finds;
  final ValueChanged<RecentFind> visit;

  @override
  SearchStartState createState() => SearchStartState();
}

class SearchStartState extends State<SearchStart> with Rereads<SearchStart> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => unawaited(_load());

  static const _each = 4;
  ShelfPage? page;
  Arrival? arriving;
  List<CollectionRef> tiles = const [];
  int request = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    final current = ++request;
    await Future.wait([_books(current), _groups(current)]);
  }

  Future<void> _look() async {
    final current = ++request;
    await _books(current);
    if (arriving == null) await _groups(current);
  }

  Future<void> _books(int current) async {
    try {
      final found = await widget.session.catalog.page();
      if (!mounted || current != request) return;
      setState(() {
        arriving = found.arriving;
        final known = page;
        if (known == null ||
            arriving == null ||
            LibraryShelf.count(found) >= LibraryShelf.count(known)) {
          page = found;
        }
      });
    } on ApiFailure catch (error) {
      if (!mounted || current != request || page != null) return;
      if (error.libraryAway) setState(() => arriving = Arrival.slow);
    } on Object catch (_) {}
  }

  Future<void> _groups(int current) async {
    try {
      final browse = widget.session.browse;
      final (authors, series) = await (
        browse.index(GroupType.author, covers: 3),
        browse.index(GroupType.series, covers: 3),
      ).wait;
      if (!mounted || current != request) return;
      setState(() => tiles = mixed(authors, series));
    } on Object catch (_) {}
  }

  static List<CollectionRef> mixed(
    List<CollectionRef> authors,
    List<CollectionRef> series,
  ) {
    List<CollectionRef> many(List<CollectionRef> all) =>
        all.where((one) => (one.count ?? 0) > 1).take(_each).toList();
    final names = many(LibraryShelf.authorsFirst(authors));
    final sets = many(LibraryShelf.seriesFirst(series));
    return [
      for (var i = 0; i < _each; i++) ...[
        if (i < names.length) names[i],
        if (i < sets.length) sets[i],
      ],
    ];
  }

  List<(CollectionRef, CoverRef?)> _dressed() {
    final worn = <String>{};
    return [
      for (final one in tiles)
        (
          one,
          one.covers.where((cover) => worn.add(cover.id)).firstOrNull ??
              one.covers.firstOrNull,
        ),
    ];
  }

  void _group(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  @override
  Widget build(BuildContext context) => LooksAgain(
    arriving: widget.session.offline ? null : arriving,
    shown: page?.total,
    look: _look,
    child: Builder(builder: _start),
  );

  static Widget _few(BuildContext context, List<Widget> rows) {
    final all = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: rows,
    );
    return displayOf(context).abreast ? Abreast([all]) : all;
  }

  Widget _start(BuildContext context) {
    final words = context.words;
    final found = page;
    final total = found == null ? null : LibraryShelf.count(found);
    if (total == 0 || total == null && arriving != null) {
      return EmptyShelf(widget.session, arriving: arriving);
    }
    final small = total != null && total < LibraryShelf.few;
    return ListenableBuilder(
      listenable: widget.finds,
      builder: (context, _) => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (arriving case final late?)
            LateLine(late)
          else if (found == null)
            const LateWords(LateLine(Arrival.loading)),
          if (widget.finds.items case final recent when recent.isNotEmpty) ...[
            FrontHeading(words.libraryRecent),
            _Recents(
              widget.session,
              recent,
              widget.visit,
              () => unawaited(widget.finds.clear()),
            ),
            gap(38),
          ],
          if (small) ...[
            FrontHeading(words.libraryOnShelfNow),
            _few(context, [
              for (final (i, book) in found!.books.indexed)
                ShelfRow(
                  widget.session,
                  book,
                  widget.open,
                  last: i == found.books.length - 1,
                ),
            ]),
          ] else if (tiles.isNotEmpty) ...[
            FrontHeading(words.libraryBrowseYours),
            TilePairs([
              for (final (one, cover) in _dressed())
                _BrowseTile(widget.session, one, cover, () => _group(one)),
            ]),
          ],
          if (found != null && !small && displayOf(context).abreast) ...[
            gap(44),
            HomeShelf(
              widget.session,
              words.libraryRecentlyAddedHeading,
              found.books,
              widget.open,
            ),
          ],
        ],
      ),
    );
  }
}

class _Recents extends StatelessWidget {
  const _Recents(this.session, this.finds, this.visit, this.clear);
  final LibrarySession session;
  final List<RecentFind> finds;
  final ValueChanged<RecentFind> visit;
  final VoidCallback clear;

  Future<void> _menu(BuildContext context) async {
    final words = context.words;
    final chosen = await showGlassMenu<VoidCallback>(
      context,
      dismiss: words.commonClose,
      origin: AlignmentDirectional.topCenter,
      width: 220,
      items: [GlassMenuItem(clear, words.libraryClearRecent, Icons.close)],
    );
    chosen?.call();
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final wide = giantText(context) ? 220.0 : 96.0;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      clipBehavior: Clip.none,
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 18,
        children: [
          for (final find in finds)
            Builder(
              key: ValueKey((find.kind, find.id)),
              builder: (context) {
                final kind = switch (find.kind) {
                  FindKind.book => words.libraryKindBook,
                  FindKind.author => words.libraryKindAuthor,
                  FindKind.series => words.libraryKindSeries,
                };
                return Press(
                  '${find.name}, $kind',
                  () => visit(find),
                  SizedBox(
                    width: wide,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        CoverPile(session, find.covers, 104),
                        gap(9),
                        WholeWords(
                          find.name,
                          PhoneText.second.size,
                          room: wide,
                          lines: largeText(context) ? 3 : 1,
                          tracking: -.2,
                        ),
                        text(kind, PhoneText.note.size, color: quiet(context)),
                      ],
                    ),
                  ),
                  radius: UiCorner.small,
                  onLongPress: () => unawaited(_menu(context)),
                );
              },
            ),
        ],
      ),
    );
  }
}

class _BrowseTile extends StatelessWidget {
  const _BrowseTile(this.session, this.group, this.cover, this.open);
  final LibrarySession session;
  final CollectionRef group;
  final CoverRef? cover;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final count = group.count ?? 0;
    final tall = largeText(context);
    Widget name(double room) => WholeWords(
      group.name,
      PhoneText.body.size,
      room: room,
      weight: FontWeight.w600,
      height: 1.16,
      tracking: -.4,
      lines: tall ? 4 : 2,
    );
    final number = text(
      grouped(context, count),
      PhoneText.second.size,
      color: quietOnTint(context),
      height: 1,
    );
    final picture = switch (cover) {
      final seen? => SeatedCover(session, seen, 74),
      null => null,
    };
    return CoverTinted(
      session,
      cover,
      (context, tint) => FrontPanel(
        '${group.name}, ${bookCount(context, count)}',
        open,
        radius: UiCorner.lifted,
        fill: tint,
        padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
        child: tall
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                spacing: 12,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 6,
                      children: [
                        name(pageRoom(context, cover == null ? 28 : 114)),
                        number,
                      ],
                    ),
                  ),
                  ?picture,
                ],
              )
            : SizedBox(
                height: 98,
                width: double.infinity,
                child: Stack(
                  children: [
                    LayoutBuilder(builder: (_, box) => name(box.maxWidth)),
                    PositionedDirectional(start: 0, bottom: 0, child: number),
                    PositionedDirectional(
                      end: 0,
                      bottom: 0,
                      child: picture ?? const SizedBox.shrink(),
                    ),
                  ],
                ),
              ),
      ),
    );
  }
}
