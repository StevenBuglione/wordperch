import 'package:material_ui/material_ui.dart';

import '../../../data/discovery.dart';
import '../../../kit.dart';
import '../../../ui/couch/panel.dart';
import '../../book_overview.dart';
import '../../couch/rows.dart';
import '../../i18n/language.dart';
import '../../i18n/language_names.dart';
import '../parts.dart' show grouped;

typedef BookFactLine = ({String name, String value});

List<BookFactLine> factLines(BuildContext context, Details details) {
  final words = context.words, about = details.about;
  final writers = details.writers.isEmpty
      ? [?details.book.author]
      : details.writers;
  final series =
      details.seriesLine(words, short: true) ??
      details.series['name'] as String?;
  return [
    if (writers.isNotEmpty)
      (
        name: words.libraryBookFactAuthors(writers.length),
        value: writers.join(', '),
      ),
    if (series != null) (name: words.libraryBookFactSeries, value: series),
    if (about['year'] case final year?)
      (name: words.libraryBookFactPublished, value: '$year'),
    if (details.genres.isNotEmpty)
      (name: words.libraryBookFactGenres, value: details.genres.join(', ')),
    if (about['language'] case final String code)
      (
        name: words.libraryBookFactLanguage,
        value: languageNames(words)[code.toLowerCase()] ?? code,
      ),
    if (about['pages'] case final int pages)
      (name: words.libraryBookFactPages, value: grouped(context, pages)),
    if (about['words'] case final int count)
      (name: words.libraryBookFactWords, value: grouped(context, count)),
    if (about['isbn'] case final isbn?) (name: 'ISBN', value: '$isbn'),
  ];
}

class CouchDetails extends StatelessWidget {
  const CouchDetails(this.details, {super.key});
  final Details details;

  @override
  Widget build(BuildContext context) => CouchPages(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: text(
            details.book.title,
            46,
            weight: FontWeight.w700,
            tracking: -1.2,
            height: 1.1,
          ),
        ),
        gap(34),
        for (final line in factLines(context, details))
          Padding(
            padding: const EdgeInsets.only(bottom: 26),
            child: MergeSemantics(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 4,
                children: [
                  text(
                    line.name,
                    CouchText.small,
                    color: Tones.of(context).secondary,
                  ),
                  text(line.value, CouchText.body, height: 1.3),
                ],
              ),
            ),
          ),
      ],
    ),
  );
}
