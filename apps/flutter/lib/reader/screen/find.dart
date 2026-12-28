import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/book_films.dart';
import '../../domain/film_number.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_segments.dart';
import '../adding/find_record.dart' show QuietLine;
import '../adding/pieces.dart';
import '../front/authors_list.dart' show AuthorName;
import '../front/parts.dart';
import '../i18n/language.dart';
import 'words.dart';

Future<void> findFilm(
  BuildContext context,
  BookFilms films, {
  required String title,
  required String? linked,
  required String? series,
  required ScreenLinkAbout about,
  required Future<bool> Function(FilmChoice choice) take,
}) => smallSheet<void>(
  context,
  _FindFilm(films, title, linked, series, about, take),
);

class _FindFilm extends StatefulWidget {
  const _FindFilm(
    this.films,
    this.title,
    this.linked,
    this.series,
    this.about,
    this.take,
  );
  final BookFilms films;
  final String title;
  final String? linked, series;
  final ScreenLinkAbout about;
  final Future<bool> Function(FilmChoice choice) take;

  @override
  State<_FindFilm> createState() => _FindFilmState();
}

class _FindFilmState extends State<_FindFilm> {
  late final title = TextEditingController(text: widget.title);
  final year = TextEditingController(), number = TextEditingController();
  late ScreenLinkAbout about = widget.about;
  ScreenKind kind = ScreenKind.film;
  ScreenFilms? found;
  String? problem;
  bool typing = false, busy = false, everything = false;
  int request = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(_look(orAll: true));
    });
  }

  @override
  void dispose() {
    title.dispose();
    year.dispose();
    number.dispose();
    super.dispose();
  }

  Future<void> _look({bool orAll = false}) async {
    final current = ++request;
    try {
      var after = await widget.films.search(title.text);
      final none = orAll && after.films.isEmpty;
      if (orAll && after.films.every((film) => film.id == widget.linked)) {
        after = await widget.films.search('');
      }
      if (!mounted || current != request) return;
      setState(() {
        found = after;
        everything = none;
        problem = null;
      });
    } on Object catch (error) {
      if (!mounted || current != request) return;
      setState(() => problem = filmProblem(context, error));
    }
  }

  Future<void> _take({ScreenFilm? film, ScreenFilmNamed? named}) async {
    if (busy) return;
    setState(() => busy = true);
    final done = await holdPage(
      context,
      () => widget.take((about: about, film: film, named: named)),
    );
    if (!mounted) return;
    if (done) return leavePage(context);
    setState(() => busy = false);
  }

  void _save() {
    final w = context.words;
    final said = title.text.trim(), when = year.text.trim();
    final typed = number.text.trim(), found = filmNumber(typed);
    final wrong = said.isEmpty
        ? w.screenNeedsTitle
        : when.isNotEmpty && filmYear(when) == null
        ? w.screenWrongYear
        : typed.isNotEmpty && found == null
        ? w.screenWrongNumber
        : null;
    setState(() => problem = wrong);
    if (wrong != null) return;
    unawaited(
      _take(
        named: ScreenFilmNamed(
          kind: kind,
          title: said,
          year: filmYear(when),
          identifiers: [
            if (found != null)
              ScreenIdentifier(kind: ScreenIdentifierKind.imdb, value: found),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return IgnorePointer(
      ignoring: busy,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    typing ? w.screenTypeIn : w.screenWhich,
                    PhoneText.heading.size,
                    weight: FontWeight.w700,
                    tracking: -.55,
                  ),
                ),
              ),
              if (typing) Pill(w.commonSave, _save, strong: true),
            ],
          ),
          gap(16),
          if (widget.series case final series?) ...[
            ReaderSegments(
              values: {
                ScreenLinkAbout.book: w.screenThisBook,
                ScreenLinkAbout.series: w.screenWholeSeries(series),
              },
              selected: about,
              choose: (one) => setState(() => about = one),
            ),
            gap(12),
          ],
          if (typing) ..._form(context) else ..._search(context),
        ],
      ),
    );
  }

  List<Widget> _search(BuildContext context) {
    final w = context.words, all = found;
    return [
      Field(
        title,
        hint: w.screenTitleHint,
        icon: Icons.search,
        changed: (_) => unawaited(_look()),
        search: () => FocusScope.of(context).unfocus(),
      ),
      gap(10),
      if (problem case final said?)
        SheetProblem(said)
      else if (all == null)
        QuietLine(w.addingFindRecordBusy)
      else ...[
        if (all.films.isEmpty || everything) QuietLine(w.screenNothing),
        for (final film in all.films) _FilmHit(film, () => _take(film: film)),
        if (all.more) QuietLine(w.screenMore),
      ],
      gap(10),
      Pill(w.screenTypeIn, () {
        request++;
        setState(() {
          typing = true;
          problem = null;
        });
      }),
    ];
  }

  List<Widget> _form(BuildContext context) {
    final w = context.words;
    return [
      ReaderSegments(
        values: {for (final one in ScreenKind.values) one: filmKind(w, one)},
        selected: kind,
        choose: (one) => setState(() => kind = one),
      ),
      gap(12),
      Field(title, hint: w.screenTitleHint),
      gap(8),
      Field(year, hint: w.screenYear, keyboard: TextInputType.number),
      gap(8),
      Field(number, hint: w.screenNumber),
      gap(10),
      if (problem case final said?) ...[SheetProblem(said), gap(10)],
      text(w.screenNumberNote, PhoneText.note.size, color: quiet(context)),
    ];
  }
}

class _FilmHit extends StatelessWidget {
  const _FilmHit(this.film, this.take);
  final ScreenFilm film;
  final VoidCallback take;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final note = [
      filmKind(w, film.kind),
      if (film.year case final year?) '$year',
      filmStanding(w, film),
    ].join(' · ');
    return Press(
      '${film.title}, $note',
      take,
      Container(
        constraints: const BoxConstraints(minHeight: 52),
        padding: const EdgeInsets.symmetric(vertical: 8),
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            AuthorName(film.title, PhoneText.body.size, lines: 2),
            text(note, PhoneText.note.size, color: quietOnTint(context)),
          ],
        ),
      ),
      radius: 10,
      grow: false,
    );
  }
}
