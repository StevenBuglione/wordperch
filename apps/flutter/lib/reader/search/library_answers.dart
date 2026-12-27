import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/key_turn.dart';
import '../../ui/wp_glyph.dart';
import '../collection_page.dart' show showGroup;
import '../collections/shelf_index.dart' show openShelf;
import '../components.dart';
import '../cover_grid.dart';
import '../front/found_row.dart';
import '../front/library_shelf.dart' show NamedShelf;
import '../front/parts.dart';
import '../front/search_group_books.dart' show MoreFound;
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import '../watch/open.dart';
import '../wide/parts.dart';
import '../wide/room.dart';
import 'library_find.dart';

class LibraryAnswers extends StatelessWidget {
  const LibraryAnswers(this.session, this.find, this.open, {super.key});
  final LibrarySession session;
  final LibraryFind find;
  final BookAction open;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: find,
    builder: (context, _) => KeyTurns(
      child: SliverMainAxisGroup(
        slivers: [
          ...switch (find) {
            LibraryFind(:final found?) => _answers(context, found),
            LibraryFind(:final problem?) => [
              KeyTurn(
                0,
                child: _box(
                  Notice(
                    problem is ApiFailure && problem.unavailable
                        ? context.words.serverUnreachable
                        : humanError(problem),
                    retry: find.refresh,
                  ),
                ),
              ),
            ],
            _ => [
              _box(
                const Padding(
                  padding: EdgeInsets.only(top: 40),
                  child: Center(child: CircularProgressIndicator.adaptive()),
                ),
              ),
            ],
          },
          if (!find.waiting) KeyTurn(2, child: _box(_everywhere(context))),
        ],
      ),
    ),
  );

  static Widget _box(Widget child) => SliverToBoxAdapter(child: WideRow(child));

  List<Widget> _answers(BuildContext context, LibraryFound found) {
    final words = context.words;
    return [
      if (found.kept)
        _box(
          _Line(
            displayOf(context).roomy
                ? words.findOnThisDevice
                : words.findOnThisPhone,
          ),
        ),
      if (found.empty)
        KeyTurn(0, child: _box(_Nothing(find, found)))
      else ...[
        KeyTurn(
          0,
          child: _box(_Names(session, open, found, key: ValueKey(found.term))),
        ),
        if (found.books.isNotEmpty) ...[
          _box(
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Semantics(
                liveRegion: true,
                child: FrontHeading(
                  bookCount(context, found.count ?? found.books.length),
                ),
              ),
            ),
          ),
          KeyTurn(
            1,
            child: CoverGrid(session, found.books, open, framed: true),
          ),
          if (found.cursor != null)
            _box(_More(find, key: ValueKey(found.books.length))),
        ],
      ],
    ];
  }

  Widget _everywhere(BuildContext context) {
    final run = session.searchFor;
    if (run == null) return const SizedBox.shrink();
    final label = context.words.findEverywhere(find.term);
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Press(
        label,
        () => run(find.term),
        Container(
          margin: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          padding: const EdgeInsets.symmetric(vertical: 12),
          constraints: const BoxConstraints(minHeight: 56),
          decoration: BoxDecoration(border: Border(top: hairline(context))),
          child: Row(
            spacing: 12,
            children: [
              WpGlyph(Icons.search, size: 20, color: quiet(context)),
              Expanded(
                child: text(
                  label,
                  PhoneText.body.size,
                  tracking: -.35,
                  lines: 4,
                ),
              ),
              WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
            ],
          ),
        ),
        radius: UiCorner.cell,
        grow: false,
      ),
    );
  }
}

class _Line extends StatelessWidget {
  const _Line(this.words);
  final String words;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 16),
    child: Semantics(
      liveRegion: true,
      child: text(
        words,
        PhoneText.second.size,
        color: quiet(context),
        tracking: -.2,
      ),
    ),
  );
}

class _Nothing extends StatelessWidget {
  const _Nothing(this.find, this.found);
  final LibraryFind find;
  final LibraryFound found;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _Line(findNothing(words, find, found.term)),
        if (found.elsewhere case final more? when more > 0)
          MoreFound(words.findInWholeLibrary(more), find.widen),
        if (found.suggestion case final near?)
          MoreFound(
            words.librarySearchDidYouMean(near),
            () => find.type(near, now: true),
          ),
      ],
    );
  }
}

class _Names extends StatefulWidget {
  const _Names(this.session, this.open, this.found, {super.key});
  final LibrarySession session;
  final BookAction open;
  final LibraryFound found;

  @override
  State<_Names> createState() => _NamesState();
}

class _NamesState extends State<_Names> {
  static const _few = 3;
  bool _all = false;

  void _group(CollectionRef one) => unawaited(
    showGroup(context, widget.session, widget.open, one.type, one.id),
  );

  void _shelf(NamedShelf one) => openShelf(
    context,
    widget.session,
    widget.open,
    one.id,
    one.name,
    list: one.list,
  );

  void _film(VideoCard one) =>
      unawaited(openFilm(context, widget.session, one, widget.open));

  Widget _abreast(BuildContext context, List<Widget> rows) {
    final across = MediaQuery.sizeOf(context).width >= WideRoom.columns ? 3 : 2;
    return Wrap(
      children: [
        for (final row in rows)
          FractionallySizedBox(widthFactor: 1 / across, child: row),
      ],
    );
  }

  Iterable<T> _some<T>(List<T> all) =>
      _all || all.length <= _few + 1 ? all : all.take(_few);

  @override
  Widget build(BuildContext context) {
    final LibraryFound(:authors, :series, :collections, :films) = widget.found;
    final rows = [
      for (final one in _some(authors))
        FoundRow.group(widget.session, one, () => _group(one)),
      for (final one in _some(series))
        FoundRow.group(widget.session, one, () => _group(one)),
      for (final one in _some(collections))
        FoundRow.shelf(widget.session, one, () => _shelf(one)),
      for (final one in _some(films))
        FoundRow.film(widget.session, one, () => _film(one)),
    ];
    final whole =
        authors.length + series.length + collections.length + films.length;
    if (rows.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 6, bottom: 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (displayOf(context).roomy) _abreast(context, rows) else ...rows,
          if (rows.length < whole)
            MoreFound(
              context.words.studyShowAll(whole),
              () => setState(() => _all = true),
            ),
        ],
      ),
    );
  }
}

class _More extends StatefulWidget {
  const _More(this.find, {super.key});
  final LibraryFind find;

  @override
  State<_More> createState() => _MoreState();
}

class _MoreState extends State<_More> {
  @override
  void initState() {
    super.initState();
    unawaited(widget.find.more());
  }

  @override
  Widget build(BuildContext context) => const SizedBox(
    height: 72,
    child: Center(child: CircularProgressIndicator.adaptive()),
  );
}
