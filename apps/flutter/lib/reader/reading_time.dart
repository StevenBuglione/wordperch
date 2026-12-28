import 'i18n/language.dart';

String spelledTime(ReaderStrings words, int minutes, {bool rounded = false}) =>
    switch (minutes) {
      < 60 => words.libraryMinutesShort(minutes),
      _ when rounded => words.libraryHoursShort((minutes / 60).round()),
      _ when minutes % 60 == 0 => words.libraryHoursShort(minutes ~/ 60),
      _ => words.libraryHoursMinutesShort(minutes ~/ 60, minutes % 60),
    };

int leadingCount(String time) =>
    int.parse(RegExp(r'^\d+').stringMatch(time) ?? '0');

String timeLeft(ReaderStrings words, String time) =>
    words.libraryTimeLeft(leadingCount(time), time);
