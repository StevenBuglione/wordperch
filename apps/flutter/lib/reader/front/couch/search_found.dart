import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../data/films.dart';
import '../../../domain/search_completions.dart';
import '../../../kit.dart';
import '../../../ui/couch/choices.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/keeper.dart';
import '../../../ui/couch/standing.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../search/results_model.dart';
import '../../shelves.dart';
import '../../watch/words.dart';
import '../library_shelf.dart' show NamedShelf;
import 'hold_menu.dart';
import 'look.dart';
import 'search_card.dart';
import 'search_chips.dart';
import 'search_order.dart';

void enterFound(FocusScopeNode scope) {
  final known = scope.focusedChild;
  if (known?.context != null && known!.canRequestFocus) {
    scope.requestFocus();
  } else {
    FocusKeeper.place(scope);
  }
}

class CouchFound extends StatefulWidget {
  const CouchFound(
    this.session,
    this.open,
    this.hits,
    this.term, {
    required this.scroll,
    required this.group,
    required this.complete,
    this.person,
    this.note,
    this.ask,
    this.heading,
    this.shelves = const [],
    this.shelf,
    this.films = const [],
    this.film,
    this.near,
    this.nothing,
    this.wider,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final SearchResults hits;
  final String term;
  final ScrollController scroll;
  final ValueChanged<CollectionRef> group;
  final ValueChanged<Json>? person, note;
  final ValueChanged<String> complete;
  final VoidCallback? ask, near;
  final String? heading, nothing;
  final ({String label, VoidCallback run})? wider;
  final List<NamedShelf> shelves;
  final ValueChanged<NamedShelf>? shelf;
  final List<VideoCard> films;
  final ValueChanged<VideoCard>? film;

  @override
  State<CouchFound> createState() => CouchFoundState();
}

class CouchFoundState extends State<CouchFound> {
  static const _edge = 72.0;
  final _cards = CouchGridHandle();
  Scope _wish = Scope.top;
  Scope get _scope => _scopes.contains(_wish) ? _wish : Scope.top;

  SearchResults get hits => widget.hits;

  bool get _empty =>
      hits.empty && widget.shelves.isEmpty && widget.films.isEmpty;

  bool enter() => _cards.enter();

  List<Scope> get _scopes => [
    Scope.top,
    if (hits.best != null || hits.books.isNotEmpty) Scope.books,
    if (hits.series.isNotEmpty) Scope.series,
    if (hits.authors.isNotEmpty) Scope.authors,
    if (widget.films.isNotEmpty) Scope.films,
  ];

  @override
  void didUpdateWidget(CouchFound oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.term != widget.term) _toStart();
  }

  void _toStart() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    _cards.bring(0);
    if (widget.scroll.hasClients) widget.scroll.jumpTo(0);
  });

  void _near(int index) {
    if (index > hits.books.length - 12) widget.near?.call();
  }

  void _show(Scope scope) {
    if (scope == _scope) return;
    setState(() => _wish = scope);
    _toStart();
  }

  FoundCard _book(CatalogBook book) =>
      FoundCard.ofBook(context, widget.session, book, () => widget.open(book));

  FoundCard _group(CollectionRef one) =>
      FoundCard.ofGroup(context, widget.session, one, () => widget.group(one));

  FoundCard _film(VideoCard one) => FoundCard.ofFilm(
    context,
    widget.session.films,
    one,
    () => widget.film?.call(one),
  );

  FoundCard? get _question => switch (widget.ask) {
    final run? => FoundCard.ofQuestion(
      context.words.librarySearchAskAbout(widget.term),
      run,
    ),
    null => null,
  };

  List<FoundCard> get _shown => switch (_scope) {
    Scope.books => [for (final book in SearchOrder.books(hits)) _book(book)],
    Scope.series => [for (final one in hits.series) _group(one)],
    Scope.authors => [for (final one in hits.authors) _group(one)],
    Scope.films => [for (final one in widget.films) _film(one)],
    _ => [
      for (final one in SearchOrder.top(hits, widget.term, films: widget.films))
        switch (one) {
          final CatalogBook book => _book(book),
          final CollectionRef group => _group(group),
          final VideoCard film => _film(film),
          _ => throw StateError('$one'),
        },
      for (final one in widget.shelves)
        FoundCard.ofShelf(
          context,
          widget.session,
          one,
          () => widget.shelf?.call(one),
        ),
      for (final one in hits.people)
        FoundCard.ofPerson(context, one, () => widget.person?.call(one)),
      for (final note in hits.notes)
        FoundCard.ofNote(note, () => widget.note?.call(note)),
      ?_question,
    ],
  };

  List<SearchCompletion> get _completions => [
    if (_empty)
      if (hits.suggestion case final near?) SearchCompletion('', '', near),
    ...SearchCompletion.of(widget.term, [
      for (final one in hits.authors) one.name,
      for (final one in hits.series) one.name,
      for (final book in SearchOrder.books(hits)) book.title,
      for (final film in widget.films) film.title,
    ]),
  ];

  String _name(Scope scope) => switch (scope) {
    Scope.books => context.words.libraryBooks,
    Scope.series => context.words.librarySeries,
    Scope.authors => context.words.libraryAuthors,
    Scope.films => filmsTitle(context.words, widget.session.films),
    _ => context.words.tvTopResults,
  };

  @override
  Widget build(BuildContext context) {
    final cards = _shown;
    return CouchScroll(controller: widget.scroll, [
      SliverToBoxAdapter(
        child: SizedBox(height: MediaQuery.paddingOf(context).top + 130),
      ),
      if (widget.term.isNotEmpty) ..._above(context),
      if (cards.isNotEmpty)
        CouchGrid(
          memory: 'search-cards',
          handle: _cards,
          count: cards.length,
          columns: 2,
          space: 38,
          between: 34,
          edge: _edge,
          height: FoundFace.extent(context),
          name: (i) => [cards[i].title, ?cards[i].facts].join(', '),
          reached: _near,
          open: (i) => cards[i].open(),
          hold: (cell, i) => switch (cards[i].book) {
            final book? => unawaited(
              showHoldMenu(cell, widget.session, book, widget.open),
            ),
            null => cards[i].open(),
          },
          cell: (context, i) => FoundFace(cards[i]),
        ),
    ]);
  }

  List<Widget> _above(BuildContext context) {
    final completions = _completions, words = context.words;
    final wider = _empty ? widget.wider : null;
    return [
      SliverToBoxAdapter(
        child: Container(
          constraints: const BoxConstraints(minHeight: 64),
          padding: const EdgeInsets.only(left: _edge),
          child: wider != null
              ? SearchChips([
                  SearchCompletion('', '', wider.label),
                ], (_) => wider.run())
              : completions.isEmpty
              ? null
              : SearchChips(completions, widget.complete),
        ),
      ),
      SliverToBoxAdapter(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(_edge, 50, 60, 54),
          child: _empty
              ? Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Semantics(
                      liveRegion: true,
                      child: text(
                        widget.nothing ?? words.tvSearchNoMatches(widget.term),
                        CouchSize.heading,
                        weight: FontWeight.w700,
                        lines: 1,
                      ),
                    ),
                    text(
                      words.tvSearchTryShorter,
                      CouchSize.note,
                      color: Tones.of(context).ink.withValues(alpha: .62),
                      lines: 1,
                    ),
                  ],
                )
              : widget.heading != null
              ? _heading(widget.heading!)
              : _tabs(context, _scopes),
        ),
      ),
    ];
  }

  Widget _heading(String heading) => Semantics(
    liveRegion: true,
    child: text(heading, CouchSize.heading, weight: FontWeight.w700, lines: 1),
  );

  Widget _tabs(BuildContext context, List<Scope> scopes) => Row(
    children: [
      const Spacer(),
      ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1190),
        child: FittedBox(
          fit: BoxFit.scaleDown,
          child: Container(
            padding: const EdgeInsets.all(6),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(40),
              border: Border.all(color: const Color(0x0dffffff)),
              color: const Color(0xff2c2c2e),
              boxShadow: const [
                BoxShadow(
                  color: Color(0x33000000),
                  blurRadius: 20,
                  offset: Offset(0, 6),
                ),
              ],
            ),
            child: CouchChoices(
              memory: 'search-tabs',
              space: 0,
              names: [for (final scope in scopes) _name(scope)],
              chosen: scopes.indexOf(_scope),
              reached: (i) => _show(scopes[i]),
              open: (i) => _show(scopes[i]),
              cell: (context, i) =>
                  _Tab(_name(scopes[i]), chosen: scopes[i] == _scope),
            ),
          ),
        ),
      ),
    ],
  );
}

class _Tab extends StatelessWidget {
  const _Tab(this.name, {required this.chosen});
  final String name;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context), ink = Tones.of(context).ink;
    return Container(
      constraints: const BoxConstraints(minHeight: 66),
      padding: const EdgeInsets.symmetric(horizontal: 30),
      decoration: BoxDecoration(
        color: up
            ? Tones.focused.canvas
            : chosen
            ? ink.withValues(alpha: .2)
            : null,
        borderRadius: BorderRadius.circular(33),
      ),
      child: Center(
        widthFactor: 1,
        child: text(
          name,
          27,
          weight: FontWeight.w600,
          color: up ? Tones.focused.ink : ink,
          lines: 1,
        ),
      ),
    );
  }
}
