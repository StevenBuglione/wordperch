import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../artwork.dart';
import '../collection_page.dart';
import '../components.dart';
import '../front/found_row.dart';
import '../front/reading_length.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import '../watch/open.dart';
import 'result_tiles.dart';
import 'results_model.dart';

class ResultList extends StatefulWidget {
  const ResultList(
    this.session,
    this.open,
    this.hits,
    this.term, {
    required this.person,
    required this.note,
    required this.ask,
    required this.suggest,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final SearchResults hits;
  final String term;
  final ValueChanged<Json> person, note;
  final VoidCallback? ask;
  final ValueChanged<String> suggest;
  @override
  State<ResultList> createState() => _Results();
}

class _Results extends State<ResultList> {
  Scope selected = Scope.top;
  SearchResults get hits => widget.hits;
  Scope get scope => hits.counts.containsKey(selected) ? selected : Scope.top;
  bool get top => scope == Scope.top;
  bool get tv => displayOf(context).couch;
  ReaderStrings get w => context.words;
  String label(Scope item) => switch (item) {
    Scope.top => tv ? w.tvSearchTop : w.librarySearchTopResults,
    Scope.books => tv ? w.tvSearchBooks : w.libraryBooks,
    Scope.people => tv ? w.tvSearchPeople : w.libraryPeople,
    Scope.series => tv ? w.tvSearchSeries : w.librarySeries,
    Scope.authors => tv ? w.tvSearchAuthors : w.libraryAuthors,
    Scope.notes => tv ? w.tvSearchNotes : w.libraryNotes,
    Scope.films => w.watchFilmsAndSeries,
  };
  Widget heading(String title) => Semantics(
    header: true,
    child: displayOf(context).mobile
        ? text(
            title,
            displayOf(context).short ? 20 : 22,
            bold: true,
            tracking: -.6,
          )
        : text(title, tv ? 24 : 15, bold: true, color: muted),
  );
  Widget column(List<Widget> children) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: tv ? 6 : 14,
    children: children,
  );
  Widget pair(Widget a, Widget b) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 32,
    children: [
      Expanded(child: a),
      Expanded(child: b),
    ],
  );
  Widget get ask => AskMatch(widget.term, widget.ask!);

  GroupMatch collection(CollectionRef group, {bool featured = false}) =>
      GroupMatch(
        widget.session,
        group,
        () => showGroup(
          context,
          widget.session,
          widget.open,
          group.type,
          group.id,
        ),
        featured: featured,
        jackets: featured ? hits.jacketsFor(group) : const [],
      );
  List<Widget> groupRows(Scope kind, List<CollectionRef> groups) => [
    if (groups.isNotEmpty && (top || scope == kind)) ...[
      if (top || !displayOf(context).mobile || displayOf(context).short)
        heading(label(kind)),
      for (final group in groups.take(
        top
            ? 3
            : tv
            ? 6
            : groups.length,
      ))
        collection(group),
    ],
  ];
  List<Widget> get people => [
    if (hits.people.isNotEmpty && (top || scope == Scope.people)) ...[
      heading(label(Scope.people)),
      for (final p in hits.people.take(
        top
            ? (tv ? 2 : 3)
            : tv
            ? 6
            : hits.people.length,
      ))
        PersonMatch(p, () => widget.person(p)),
    ],
  ];
  List<Widget> get films => [
    if (hits.films.isNotEmpty && (top || scope == Scope.films)) ...[
      heading(label(Scope.films)),
      for (final one in hits.films.take(top ? 3 : hits.films.length))
        FoundRow.film(
          widget.session,
          one,
          () => unawaited(openFilm(context, widget.session, one, widget.open)),
        ),
    ],
  ];
  List<Widget> get notes => [
    if (hits.notes.isNotEmpty && (top || scope == Scope.notes)) ...[
      if (!tv) heading(w.librarySearchInNotes),
      for (final n in hits.notes.take(
        tv
            ? (top ? 1 : 2)
            : top
            ? 3
            : hits.notes.length,
      ))
        NoteMatch(n, () => widget.note(n)),
    ],
  ];

  List<Widget> standard() {
    final d = displayOf(context);
    final phone = d.mobile && !d.short;
    final promoted = top && phone ? hits.collectionFor(widget.term) : null;
    final best = promoted == null ? hits.best : null;
    List<CollectionRef> remaining(List<CollectionRef> groups) =>
        promoted == null ? groups : (groups.toList()..remove(promoted));
    final paired =
        top &&
        best != null &&
        !displayOf(context).mobile &&
        hits.notes.isNotEmpty;
    final rest = [
      if (promoted != null &&
          hits.best != null &&
          !hits.books.any((b) => b.id == hits.best?.id))
        hits.best!,
      ...hits.books.where((b) => !top || b.id != best?.id),
    ];
    final series = remaining(hits.series);
    final authors = remaining(hits.authors);
    final otherSections =
        hits.people.isNotEmpty ||
        hits.notes.isNotEmpty ||
        hits.films.isNotEmpty ||
        series.isNotEmpty ||
        authors.isNotEmpty;
    final lead = [
      if (promoted != null) collection(promoted, featured: true),
      if (top && best != null) ...[
        if (!phone) heading(w.librarySearchTopResult),
        BookMatch(widget.session, best, () => widget.open(best), best: true),
        if (paired && widget.ask != null) ask,
      ],
    ];
    return [
      if (paired) pair(column(lead), column(notes)) else ...lead,
      ...people,
      if (!paired) ...notes,
      ...groupRows(Scope.series, series),
      ...groupRows(Scope.authors, authors),
      ...films,
      if ((top || scope == Scope.books) && rest.isNotEmpty) ...[
        if (!phone || (top && otherSections)) heading(w.libraryBooks),
        for (final b in rest.take(top ? 6 : hits.books.length))
          BookMatch(widget.session, b, () => widget.open(b)),
      ],
      if (top && !paired && widget.ask != null) ask,
    ];
  }

  List<Widget> television() {
    final seen = <String>{};
    final books = [
      ?hits.best,
      ...hits.books,
    ].where((b) => seen.add(b.id)).take(top ? 4 : 5).toList();
    final series = groupRows(Scope.series, hits.series),
        authors = groupRows(Scope.authors, hits.authors);
    final cards = notes;
    return [
      if ((top || scope == Scope.books) && books.isNotEmpty)
        LayoutBuilder(
          builder: (context, box) {
            final width = (box.maxWidth / 6).clamp(46.0, 180.0);
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: width * .18,
              children: [
                for (final book in books)
                  Press(
                    book.title,
                    () => widget.open(book),
                    SizedBox(
                      width: width,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 8,
                        children: [
                          BookCover(widget.session, book, width * 1.45),
                          text(
                            book.title,
                            24,
                            bold: true,
                            lines: 1,
                            phone: PhoneText.heading,
                          ),
                          text(
                            book.percent > 0
                                ? soFar(context, book, short: true)
                                : book.author ?? '',
                            22,
                            color: muted,
                            lines: 1,
                            phone: PhoneText.lead,
                          ),
                        ],
                      ),
                    ),
                    radius: 10,
                  ),
              ],
            );
          },
        ),
      if (series.isNotEmpty && authors.isNotEmpty)
        pair(column(series), column(authors))
      else ...[
        ...series,
        ...authors,
      ],
      if (people.isNotEmpty) column(people),
      if (films.isNotEmpty) column(films),
      if (cards.length == 2) pair(cards.first, cards.last) else ...cards,
      if (top && widget.ask != null)
        Align(
          alignment: Alignment.centerLeft,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 720),
            child: ask,
          ),
        ),
    ];
  }

  List<Widget> empty() {
    final term = widget.term,
        near = hits.suggestion,
        canAsk = widget.ask != null;
    return [
      heading(
        tv ? w.tvSearchNoMatches(term) : w.librarySearchNoMatchesFor(term),
      ),
      if (!tv)
        text(
          near != null
              ? (canAsk
                    ? w.librarySearchDidYouMeanAsk(near)
                    : w.librarySearchDidYouMean(near))
              : (canAsk ? w.librarySearchShorterAsk : w.librarySearchShorter),
          16,
          color: muted,
          phone: PhoneText.second,
        )
      else if (near == null)
        text(w.tvSearchTryShorter, 26, color: muted, phone: PhoneText.heading),
      if (near != null)
        Align(
          alignment: Alignment.centerLeft,
          child: action(
            tv ? w.tvSearchDidYouMean(near) : w.librarySearchFor(near),
            Icons.search,
            () => widget.suggest(near),
            tv: tv,
          ),
        ),
      if (canAsk) ask,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final rows = hits.empty
        ? empty()
        : tv
        ? television()
        : standard();
    final d = displayOf(context);
    final phone = d.mobile && !d.short;
    return SliverMainAxisGroup(
      slivers: [
        if (!d.mobile || hits.counts.length > 1)
          SliverToBoxAdapter(
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                spacing: tv
                    ? 12
                    : phone
                    ? 2
                    : 8,
                children: [
                  for (final entry in hits.counts.entries)
                    _SearchScope(
                      title: label(entry.key),
                      label: [
                        label(entry.key),
                        if (!tv && entry.value > 0) '${entry.value}',
                      ].join('  '),
                      selected: scope == entry.key,
                      select: () => setState(() => selected = entry.key),
                    ),
                ],
              ),
            ),
          ),
        SliverPadding(
          padding: EdgeInsets.only(
            top: tv
                ? 28
                : phone
                ? 8
                : 14,
            bottom: 44,
          ),
          sliver: SliverList.separated(
            key: ValueKey(scope),
            itemCount: rows.length,
            separatorBuilder: (context, i) {
              if (phone &&
                  rows[i] is! Semantics &&
                  rows[i + 1] is! Semantics &&
                  rows[i] is! NoteMatch &&
                  rows[i + 1] is! NoteMatch) {
                return Divider(
                  height: 1,
                  thickness: .5,
                  indent: 78,
                  color: Tones.of(context).ink.withValues(alpha: .18),
                );
              }
              return gap(tv ? 32 : 14);
            },
            itemBuilder: (_, i) => rows[i],
          ),
        ),
      ],
    );
  }
}

class _SearchScope extends StatelessWidget {
  const _SearchScope({
    required this.title,
    required this.label,
    required this.selected,
    required this.select,
  });
  final String title, label;
  final bool selected;
  final VoidCallback select;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final d = displayOf(context);
    if (!d.mobile || d.short) {
      final tv = d.couch;
      return ChoiceChip(
        showCheckmark: false,
        materialTapTargetSize: MaterialTapTargetSize.padded,
        visualDensity: VisualDensity.standard,
        label: FitLine(
          Text(label, style: type(tv ? 22 : 15, bold: true, color: tone.ink)),
        ),
        backgroundColor: tone.ink.withValues(alpha: .06),
        selectedColor: tone.ink.withValues(alpha: .16),
        padding: EdgeInsets.symmetric(
          horizontal: tv ? 16 : 6,
          vertical: tv ? 14 : 8,
        ),
        selected: selected,
        onSelected: (_) => select(),
        shape: const StadiumBorder(),
        side: BorderSide.none,
      );
    }
    return Semantics(
      selected: selected,
      child: Press(
        label,
        select,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44, minWidth: 44),
          child: Center(
            child: AnimatedContainer(
              duration: motion(context, 180),
              curve: Curves.easeOut,
              decoration: BoxDecoration(
                color: !selected
                    ? Colors.transparent
                    : tone == Tones.contrast
                    ? GlassSurface.selection(context)
                    : tone.ink.withValues(alpha: tone.isDark ? .17 : .1),
                borderRadius: BorderRadius.circular(30),
              ),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
              child: text(
                title,
                17,
                tracking: -.3,
                weight: selected ? FontWeight.w600 : FontWeight.w500,
                color: selected && tone == Tones.contrast
                    ? tone.canvas
                    : selected
                    ? tone.ink
                    : tone.secondary,
              ),
            ),
          ),
        ),
        grow: false,
      ),
    );
  }
}
