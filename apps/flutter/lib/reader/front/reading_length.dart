import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/recorded_copy.dart';
import '../../domain/reading_pace.dart';
import '../book_standing.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import 'parts.dart';

String? spellMinutes(BuildContext context, int? minutes) {
  if (minutes == null) return null;
  final giant = giantText(context);
  final time = spelledTime(
    context.words,
    minutes,
    rounded: giant || minutes >= 600 || minutes % 60 < 5,
  );
  return giant ? time.replaceAll(' ', '\u00a0') : time;
}

int heardMinutes(BuildContext context, Duration time) =>
    (time.inSeconds / (StyleScope.of(context)?.settings.recordedRate ?? 1) / 60)
        .round()
        .clamp(1, 99999);

int? readingMinutes(BuildContext context, CatalogBook book) =>
    switch (book.recording) {
      RecordedCopy(alone: true, :final length) =>
        length == null ? null : heardMinutes(context, length),
      _ => StyleScope.pace(context).minutes(book.words, book.minutes),
    };

int? minutesLeft(BuildContext context, CatalogBook book, [ReadingPace? told]) {
  if (book.status == 'finished') return 0;
  if (book.heard case RecordedCopy(:final left)) {
    return left == null ? null : heardMinutes(context, left);
  }
  final pace = told ?? StyleScope.pace(context);
  return book.wordsLeft != null || book.minutesLeft != null
      ? pace.minutes(book.wordsLeft, book.minutesLeft)
      : pace.minutes(book.words, book.minutes, fraction: book.percent / 100);
}

String? readingLength(BuildContext context, CatalogBook book) =>
    spellMinutes(context, readingMinutes(context, book));

String? placeStanding(BuildContext context, CatalogBook book) =>
    switch (book.status) {
      'finished' => context.words.libraryFilterFinished,
      _ when book.heard?.percent != null => switch (spellMinutes(
        context,
        minutesLeft(context, book),
      )) {
        final time? => context.words.libraryTimeLeft(time),
        null => null,
      },
      'reading' when book.startedIn != null => context.words.readSoFar(book),
      'reading' => switch (spellMinutes(context, minutesLeft(context, book))) {
        final time? => context.words.libraryTimeLeft(time),
        null => context.words.readSoFar(book),
      },
      _ => readingLength(context, book),
    };

String soFar(BuildContext context, CatalogBook book, {bool short = false}) {
  final words = context.words;
  final left = book.heard?.percent == null
      ? null
      : placeStanding(context, book);
  return left ?? (short ? words.readSoFarShort(book) : words.readSoFar(book));
}

String? ratingName(BuildContext context, CatalogBook book) =>
    switch (book.rating) {
      'loved' => context.words.libraryFinishedLoved,
      'liked' => context.words.libraryFinishedLiked,
      'not' => context.words.libraryFinishedNotForMe,
      _ => null,
    };

String finishedOn(BuildContext context, int? seconds) {
  if (seconds == null) return context.words.libraryFilterFinished;
  final ended = DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  final locale = MaterialLocalizations.of(context);
  return context.words.libraryFinishedOn(
    ended.year == DateTime.now().year
        ? locale.formatShortMonthDay(ended)
        : locale.formatMonthYear(ended),
  );
}

String? stepStanding(BuildContext context, CatalogBook book) {
  if (book.status != 'finished') return placeStanding(context, book);
  return [
    finishedOn(context, book.finishedAt),
    ?ratingName(context, book),
  ].join('  ·  ');
}
