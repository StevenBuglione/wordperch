import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/films.dart' show VideoCard;
import '../../domain/note_markup.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notes/placed.dart';
import '../search/result_tiles.dart';
import '../search/results_model.dart';
import '../shelves.dart';
import '../watch/open.dart';
import '../watch/words.dart';
import '../wide/found_columns.dart';
import 'author_page.dart';
import 'authors_list.dart';
import 'book_shelf.dart';
import 'cover_faces.dart';
import 'found_row.dart';
import 'library_sections.dart';
import 'parts.dart';
import 'reading_button.dart';
import 'reading_length.dart';
import 'search_group_books.dart';
import 'seated_cover.dart';

class SearchFound extends StatefulWidget {
  const SearchFound(
    this.session,
    this.open,
    this.hits,
    this.term, {
    required this.group,
    required this.person,
    required this.note,
    required this.suggest,
    this.ask,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final SearchResults hits;
  final String term;
  final ValueChanged<CollectionRef> group;
  final ValueChanged<Json> person, note;
  final ValueChanged<String> suggest;
  final VoidCallback? ask;

  @override
  State<SearchFound> createState() => _SearchFoundState();
}

class _SearchFoundState extends State<SearchFound> {
  static const _few = 5;
  bool all = false, _allFilms = false;

  SearchResults get hits => widget.hits;

  Widget _edged(Widget child) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: child,
  );

  Widget? get _ask => switch (widget.ask) {
    final run? => _edged(
      AskMatch(widget.term, run, snug: displayOf(context).abreast),
    ),
    null => null,
  };

  String _notes(ReaderStrings words) =>
      hits.notes.every((note) => note['kind'] == 'highlight')
      ? words.libraryInYourHighlights
      : words.librarySearchInNotes;

  void _film(VideoCard one) =>
      unawaited(openFilm(context, widget.session, one, widget.open));

  Iterable<VideoCard> get _films {
    final films = hits.films;
    return _allFilms || films.length <= _few + 1 ? films : films.take(_few);
  }

  List<Widget> _filmRows(ReaderStrings words) => [
    for (final one in _films)
      FoundRow.film(widget.session, one, () => _film(one)),
    if (_films.length < hits.films.length)
      MoreFound(
        words.studyShowAll(hits.films.length),
        () => setState(() => _allFilms = true),
      ),
  ];

  static FoundPart _part(String title, num rows, List<Widget> children) =>
      (weight: rows + .6, child: _stacked([FrontHeading(title), ...children]));

  static Widget _stacked(List<Widget> parts) =>
      Column(crossAxisAlignment: CrossAxisAlignment.start, children: parts);

  List<Widget> _none(BuildContext context) {
    final words = context.words;
    final near = hits.suggestion, canAsk = widget.ask != null;
    return [
      FrontHeading(
        words.librarySearchNoMatchesFor(widget.term),
        why: near == null
            ? canAsk
                  ? words.librarySearchShorterAsk
                  : words.librarySearchShorter
            : canAsk
            ? words.librarySearchDidYouMeanAsk(near)
            : words.librarySearchDidYouMean(near),
      ),
      if (near != null) ...[
        _edged(
          FrontButton(
            words.librarySearchFor(near),
            () => widget.suggest(near),
            icon: Icons.search,
            height: 44,
          ),
        ),
        gap(20),
      ],
      ?_ask,
    ];
  }

  List<Widget> _some(BuildContext context) {
    final words = context.words;
    final promoted = hits.collectionFor(widget.term);
    final best = promoted == null ? hits.best : null;
    final matching = [
      if (promoted != null)
        if (hits.best case final top?
            when hits.books.every((book) => book.id != top.id))
          top,
      ...hits.books.where((book) => book.id != best?.id),
    ];
    final within = [
      if (promoted != null)
        ...matching.where((book) => SearchResults.belongs(book, promoted)),
    ];
    final books = matching.where((book) => !within.contains(book)).toList();
    final series = hits.series.where((one) => one != promoted).toList();
    final authors = hits.authors.where((one) => one != promoted).toList();
    final shown = all || books.length <= _few + 1 ? books : books.take(_few);
    final films = hits.films;
    final others =
        books.isNotEmpty ||
        series.isNotEmpty ||
        authors.isNotEmpty ||
        films.isNotEmpty;
    final lead = [
      if (promoted != null) ...[
        _BestGroup(widget.session, promoted, () => widget.group(promoted)),
        FoundGroupBooks(
          widget.session,
          promoted,
          widget.open,
          () => widget.group(promoted),
          within,
          key: ValueKey((promoted.type, promoted.id)),
        ),
      ] else if (best != null)
        _BestBook(widget.session, best, widget.open),
    ];
    final also = [
      if (others) ...[
        FrontHeading(words.libraryAlsoMatching),
        for (final book in shown)
          ShelfRow(
            key: ValueKey(book.id),
            widget.session,
            book,
            widget.open,
            linked: true,
            last:
                book == books.last &&
                series.isEmpty &&
                authors.isEmpty &&
                films.isEmpty,
          ),
        if (shown.length < books.length)
          MoreFound(
            words.studyShowAll(books.length),
            () => setState(() => all = true),
          ),
        for (final one in series)
          _SeriesFound(widget.session, one, () => widget.group(one)),
        for (final one in authors)
          WriterRow(
            key: ValueKey((one.type, one.id)),
            widget.session,
            one,
            () => widget.group(one),
            last: one == authors.last && films.isEmpty,
          ),
        ..._filmRows(words),
      ],
    ];
    if (displayOf(context).abreast) {
      return [
        FoundColumns(last: _ask, [
          if (promoted != null) ...[
            (weight: 2.2, child: lead.first),
            _part(words.libraryBooks, 6.5, [lead.last]),
          ] else if (lead.isNotEmpty)
            (weight: 2.8, child: _stacked(lead)),
          if (books.isNotEmpty)
            _part(words.libraryBooks, shown.length, [
              for (final book in shown)
                ShelfRow(
                  key: ValueKey(book.id),
                  widget.session,
                  book,
                  widget.open,
                  linked: true,
                  last: book == books.last,
                ),
              if (shown.length < books.length)
                MoreFound(
                  words.studyShowAll(books.length),
                  () => setState(() => all = true),
                ),
            ]),
          if (authors.isNotEmpty)
            _part(words.libraryAuthors, authors.length, [
              for (final one in authors)
                WriterRow(
                  key: ValueKey((one.type, one.id)),
                  widget.session,
                  one,
                  () => widget.group(one),
                  last: one == authors.last,
                ),
            ]),
          if (series.isNotEmpty)
            _part(words.librarySeries, series.length, [
              for (final one in series)
                _SeriesFound(
                  widget.session,
                  one,
                  () => widget.group(one),
                  inLine: true,
                ),
            ]),
          if (films.isNotEmpty)
            _part(
              filmsTitle(words, widget.session.films),
              _films.length,
              _filmRows(words),
            ),
          if (hits.people.isNotEmpty)
            _part(words.libraryPeople, hits.people.length, [
              for (final person in hits.people)
                _edged(PersonMatch(person, () => widget.person(person))),
            ]),
          if (hits.notes.isNotEmpty)
            _part(_notes(words), hits.notes.length * 1.4, [
              for (final note in hits.notes)
                _FoundNote(note, () => widget.note(note)),
            ]),
        ]),
      ];
    }
    return [
      ...lead,
      if (others) gap(34),
      ...also,
      if (hits.people.isNotEmpty) ...[
        gap(34),
        FrontHeading(words.libraryPeople),
        for (final person in hits.people)
          _edged(PersonMatch(person, () => widget.person(person))),
      ],
      if (hits.notes.isNotEmpty) ...[
        gap(34),
        FrontHeading(_notes(words)),
        for (final note in hits.notes)
          _FoundNote(note, () => widget.note(note)),
      ],
      if (_ask case final ask?) ...[gap(20), ask],
    ];
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: hits.empty ? _none(context) : _some(context),
  );
}

class _BestBook extends StatelessWidget {
  const _BestBook(this.session, this.book, this.open);
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final standing = placeStanding(context, book);
    final giant = giantText(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: CoverTinted(
        session,
        CoverRef.of(book),
        (context, tint) => FrontPanel(
          words.libraryBestMatch(book.title),
          () => open(book),
          fill: tint,
          child: BesideOrBelow(
            CoverButton(session, book, giant ? 150 : 176, open),
            gap: 18,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  book.title,
                  PhoneText.heading.size,
                  room: pageRoom(context, giant ? 36 : 184),
                  weight: FontWeight.w700,
                  tracking: -.65,
                  height: 1.1,
                  lines: 4,
                ),
                if (book.author case final author?) ...[
                  gap(4),
                  text(author, PhoneText.body.size, tracking: -.35, lines: 2),
                ],
                if (standing != null) ...[
                  gap(4),
                  text(
                    standing,
                    PhoneText.second.size,
                    color: quietOnTint(context),
                    tracking: -.2,
                  ),
                ],
                gap(18),
                ReadingButton(
                  session,
                  book,
                  open,
                  height: 44,
                  room: pageRoom(context, giant ? 36 : 184),
                  label: book.status == 'unread' && !book.recorded
                      ? words.libraryReadNow
                      : null,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _BestGroup extends StatelessWidget {
  const _BestGroup(this.session, this.group, this.open);
  final LibrarySession session;
  final CollectionRef group;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final author = group.type == GroupType.author;
    final standing = author
        ? WriterRow.standing(context, group)
        : seriesStanding(context, group);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: CoverTinted(
        session,
        group.covers.firstOrNull,
        (context, tint) => FrontPanel(
          context.words.libraryBestMatch('${group.name}, $standing'),
          open,
          fill: tint,
          child: BesideOrBelow(
            CoverPile(session, group.covers, 132, step: 12),
            gap: 18,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  group.name,
                  PhoneText.heading.size,
                  room: pageRoom(context, giantText(context) ? 36 : 168),
                  weight: FontWeight.w700,
                  tracking: -.65,
                  height: 1.1,
                  lines: 4,
                ),
                gap(5),
                text(
                  standing,
                  PhoneText.second.size,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _SeriesFound extends StatelessWidget {
  const _SeriesFound(
    this.session,
    this.series,
    this.open, {
    this.inLine = false,
  });
  static const _step = 6.0;
  final LibrarySession session;
  final CollectionRef series;
  final VoidCallback open;
  final bool inLine;

  @override
  Widget build(BuildContext context) {
    final line = [
      context.words.libraryKindSeries,
      seriesStanding(context, series),
    ].join('  ·  ');
    return Press(
      '${series.name}, $line',
      open,
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 86),
          child: Row(
            spacing: 14,
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(
                  minWidth: inLine
                      ? SeatedCover.measure(null, 62, null).width + 2 * _step
                      : 0,
                ),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  widthFactor: 1,
                  heightFactor: 1,
                  child: CoverPile(session, series.covers, 62, step: _step),
                ),
              ),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    text(
                      series.name,
                      PhoneText.body.size,
                      lines: largeText(context) ? 4 : 2,
                      tracking: -.35,
                    ),
                    text(line, PhoneText.second.size, color: quiet(context)),
                  ],
                ),
              ),
              WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
            ],
          ),
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}

class _FoundNote extends StatelessWidget {
  const _FoundNote(this.note, this.open);
  final Json note;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final quote = withoutGaps(note['quote'] as String? ?? '').trim();
    final said = noteWords(note['body'] as String? ?? '');
    final own = [
      previewed(withoutGaps(said.front)),
      previewed(withoutGaps(said.back)),
    ].where((line) => line.isNotEmpty).join('\n');
    final chapter = notePlace(context.words, note);
    final place = [
      ?note['bookTitle'] as String?,
      if (chapter.isNotEmpty) chapter,
    ].join(', ');
    final marked = quote.isEmpty ? '' : context.words.quoted(quote);
    final title = note['title'] as String? ?? '';
    final lead = own.isNotEmpty || marked.isNotEmpty ? own : title;
    final child = Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 7,
        children: [
          if (marked.isNotEmpty)
            text(
              marked,
              PhoneText.lead.size,
              book: true,
              height: 1.25,
              lines: 5,
            ),
          if (lead.isNotEmpty)
            text(lead, PhoneText.body.size, height: 1.3, lines: 4),
          if (place.isNotEmpty)
            text(place, PhoneText.second.size, color: quiet(context)),
        ],
      ),
    );
    if (note['bookId'] == null) return child;
    return Press(
      [marked, lead, place].where((line) => line.isNotEmpty).join(', '),
      open,
      SizedBox(width: double.infinity, child: child),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}
