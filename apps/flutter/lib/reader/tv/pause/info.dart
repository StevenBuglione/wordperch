import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../book_year.dart';
import '../../front/couch/tales.dart';
import '../../front/seated_cover.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_session.dart';
import 'cards.dart';

class PauseInfo extends StatelessWidget {
  const PauseInfo(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

  String _facts(BuildContext context, ReaderStrings words, BookTale tale) => [
    ?book.author,
    if (tale.genres.firstOrNull case final genre? when genre.isNotEmpty)
      genre[0].toUpperCase() + genre.substring(1),
    if (tale.year case final year?) yearName(context, year),
    ?tale.place(words, short: true),
    if (r.bookFraction case final share?)
      words.libraryPercentRead((share * 100).round()),
  ].join('  ·  ');

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: BookTales.of(session).read(book),
    initialData: BookTales.of(session).now(book),
    builder: (context, found) {
      final tale = found.requireData;
      return PauseFacts(
        SeatedCover(session, CoverRef.of(book), PauseStrip.tall, marked: false),
        book.title,
        _facts(context, context.words, tale),
        tale.about,
      );
    },
  );
}

class PauseFacts extends StatelessWidget {
  const PauseFacts(
    this.picture,
    this.title,
    this.facts,
    this.about, {
    super.key,
  });
  final Widget? picture;
  final String title, facts;
  final String? about;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 36,
    children: [
      ?picture,
      Expanded(child: _words(context)),
    ],
  );

  Widget _words(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      _line(title, 34, FontWeight.w700),
      gap(4),
      _line(facts, 25, FontWeight.w600),
      gap(12),
      if (about case final about?)
        Expanded(
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.15,
            child: text(
              about,
              27,
              height: 1.36,
              color: white.withValues(alpha: .86),
              lines: 3,
            ),
          ),
        ),
    ],
  );

  Widget _line(String said, double size, FontWeight weight) => FittedWords(
    said,
    size,
    weight: weight,
    height: 1.25,
    lines: 1,
    book: false,
  );
}
