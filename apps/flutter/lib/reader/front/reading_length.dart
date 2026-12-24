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

int? readingMinutes(BuildContext context, CatalogBook book) =>
    StyleScope.pace(context).minutes(book.words, book.minutes);

int? minutesLeft(BuildContext context, CatalogBook book) {
  if (book.status == 'finished') return 0;
  final pace = StyleScope.pace(context);
  return book.wordsLeft != null || book.minutesLeft != null
      ? pace.minutes(book.wordsLeft, book.minutesLeft)
      : pace.minutes(book.words, book.minutes, fraction: book.percent / 100);
}

String? readingLength(BuildContext context, CatalogBook book) =>
    spellMinutes(context, readingMinutes(context, book));

String? placeStanding(BuildContext context, CatalogBook book) =>
    switch (book.status) {
      'finished' => context.words.libraryFilterFinished,
      'reading' => switch (spellMinutes(context, minutesLeft(context, book))) {
        final time? => context.words.libraryTimeLeft(time),
        null => context.words.libraryPercentRead(book.percent),
      },
      _ => readingLength(context, book),
    };
