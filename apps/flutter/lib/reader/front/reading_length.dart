import 'package:flutter/widgets.dart';

import '../../data/catalog.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import 'parts.dart';

String? spellMinutes(BuildContext context, int? minutes) {
  final words = context.words;
  return switch (minutes) {
    null => null,
    < 60 => words.libraryMinutesShort(minutes),
    _ when minutes % 60 < 5 || minutes >= 600 || giantText(context) =>
      words.libraryHoursShort((minutes / 60).round()),
    _ => words.libraryHoursMinutesShort(minutes ~/ 60, minutes % 60),
  };
}

String? readingLength(BuildContext context, CatalogBook book) => spellMinutes(
  context,
  StyleScope.pace(context).minutes(book.words, book.minutes),
);
