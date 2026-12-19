import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'book_overview.dart';
import 'components.dart';
import 'i18n/language.dart';

class BookInformation extends StatelessWidget {
  const BookInformation(
    this.detail, {
    required this.writer,
    required this.series,
    super.key,
  });
  final Details detail;
  final ValueChanged<String> writer;
  final VoidCallback? series;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final about = detail.about;
    final people = detail.writers;
    final languages = {
      'en': w.libraryLanguageEn,
      'fr': w.libraryLanguageFr,
      'de': w.libraryLanguageDe,
      'es': w.libraryLanguageEs,
      'it': w.libraryLanguageIt,
      'pt': w.libraryLanguagePt,
      'nl': w.libraryLanguageNl,
      'ja': w.libraryLanguageJa,
      'zh': w.libraryLanguageZh,
      'ru': w.libraryLanguageRu,
      'la': w.libraryLanguageLa,
      'el': w.libraryLanguageEl,
      'sv': w.libraryLanguageSv,
      'pl': w.libraryLanguagePl,
    };
    Widget fact(String label, Widget child) => Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 16,
      children: [
        SizedBox(width: 110, child: text(label, 14, color: muted)),
        Expanded(child: child),
      ],
    );
    Widget link(String label, VoidCallback tap) =>
        Press(label, tap, text(label, 14, bold: true), radius: 6);
    final seriesName =
        detail.seriesLine(w, short: true) ?? detail.series['name'] as String?;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 8,
      children: [
        text(
          about['summary'] as String? ?? w.libraryBookNoDescription,
          16,
          height: 1.5,
        ),
        gap(2),
        if (people.isNotEmpty)
          fact(
            w.libraryBookFactAuthors(people.length),
            Wrap(
              spacing: 12,
              runSpacing: 12,
              children: [for (final p in people) link(p, () => writer(p))],
            ),
          )
        else if (detail.book.author case final name?)
          fact(w.libraryBookFactAuthors(1), link(name, () => writer(name))),
        if (seriesName != null)
          fact(
            w.libraryBookFactSeries,
            series == null ? text(seriesName, 14) : link(seriesName, series!),
          ),
        if (about['year'] case final year?)
          fact(w.libraryBookFactPublished, text('$year', 14)),
        if (detail.genres.isNotEmpty)
          fact(w.libraryBookFactGenres, text(detail.genres.join(', '), 14)),
        if (about['language'] case final String code)
          fact(
            w.libraryBookFactLanguage,
            text(languages[code.toLowerCase()] ?? code, 14),
          ),
        if (about['pages'] case final pages?)
          fact(w.libraryBookFactPages, text('$pages', 14)),
        if (about['words'] case final int words)
          fact(
            w.libraryBookFactWords,
            text(
              words >= 1000
                  ? w.libraryBookWordsThousands((words + 500) ~/ 1000)
                  : '$words',
              14,
            ),
          ),
        if (about['isbn'] case final isbn?) fact('ISBN', text('$isbn', 14)),
      ],
    );
  }
}

class BookNotes extends StatelessWidget {
  const BookNotes(this.detail, this.open, {super.key});
  final Details detail;
  final ValueChanged<Json> open;

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    if (detail.notes.isEmpty) {
      return text(
        context.words.libraryBookNotesEmpty,
        tv ? 24 : 15,
        color: muted,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 16,
      children: [
        for (final note in detail.notes)
          Builder(
            builder: (c) {
              final chapter = note['chapter'] as String? ?? '';
              final quote = note['quote'] as String?;
              final body = note['body'] as String? ?? '';
              final card = Container(
                padding: EdgeInsets.all(tv ? 24 : 16),
                decoration: pane(
                  radius: 16,
                  fill: Tones.of(context).surface(context),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 8,
                  children: [
                    if (chapter.isNotEmpty)
                      text(chapter, tv ? 22 : 13, color: muted),
                    if (quote != null)
                      text(quote, tv ? 28 : 19, book: true, height: 1.38),
                    if (body.isNotEmpty && body != quote)
                      text(body, tv ? 24 : 16, height: 1.45),
                  ],
                ),
              );
              if (!detail.canRead ||
                  note['bookId'] != detail.book.id ||
                  note['href'] == null) {
                return card;
              }
              return Press(
                [
                  chapter,
                  ?quote,
                  if (body != quote) body,
                ].where((v) => v.isNotEmpty).join(', '),
                () => open(note),
                card,
                radius: 16,
              );
            },
          ),
      ],
    );
  }
}

class BookGuide extends StatelessWidget {
  const BookGuide(this.detail, {super.key});
  final Details detail;
  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).couch) {
      return Column(
        children: [
          for (final info in detail.enrichments)
            ExpansionTile(
              tilePadding: EdgeInsets.zero,
              title: Text(info['title'] as String),
              children: [
                ListTile(
                  title: Text(info['valueText'] as String),
                  subtitle: Text(info['quote'] as String? ?? ''),
                ),
              ],
            ),
        ],
      );
    }
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      padding: const EdgeInsets.symmetric(horizontal: 90),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 28,
        children: [
          for (final info in detail.enrichments)
            Container(
              width: 520,
              padding: const EdgeInsets.all(26),
              decoration: pane(radius: 22),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 12,
                children: [
                  if (info['category'] case final String name)
                    text(name, 22, color: muted),
                  text(info['title'] as String, 26, bold: true, lines: 2),
                  text(
                    info['valueText'] as String,
                    26,
                    book: true,
                    height: 1.4,
                    lines: 6,
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
