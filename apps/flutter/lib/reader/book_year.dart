import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../data/discovery.dart';
import 'i18n/language.dart';

typedef YearFact = ({String name, String value});

String yearName(BuildContext context, int value) =>
    value < 0 ? context.words.libraryYearBc(-value) : '$value';

String? firstYear(BuildContext context, CatalogBook book) =>
    switch (book.firstPublished) {
      final year? when year != 0 => yearName(context, year),
      _ => null,
    };

List<YearFact> yearFacts(BuildContext context, Details detail) {
  final words = context.words;
  final first = firstYear(context, detail.book);
  final edition = switch (detail.about['year']) {
    final int year => yearName(context, year),
    _ => null,
  };
  return [
    if (first != null) (name: words.addingFactFirstPublished, value: first),
    if (edition != null && edition != first)
      (name: words.libraryBookFactThisEdition, value: edition),
  ];
}
