import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../book_year.dart';
import '../../front/couch/tales.dart';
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
      return PauseFacts(_facts(context, context.words, tale), tale.about);
    },
  );
}

class PauseFacts extends StatelessWidget {
  const PauseFacts(this.facts, this.about, {super.key});
  final String facts;
  final String? about;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      gap(6),
      FittedWords(
        facts,
        27,
        weight: FontWeight.w600,
        height: 1.25,
        lines: 1,
        book: false,
      ),
      gap(14),
      if (about case final about?)
        Expanded(
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.15,
            child: text(
              about,
              29,
              height: 1.4,
              color: white.withValues(alpha: .86),
              lines: 4,
            ),
          ),
        ),
    ],
  );
}
