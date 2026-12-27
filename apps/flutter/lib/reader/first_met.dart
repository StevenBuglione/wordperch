import 'i18n/language.dart';

int? _printed(Object? chapter) => switch (chapter) {
  final int number when number > 0 => number,
  _ => null,
};

String metInBook(ReaderStrings words, int times, Object? first) =>
    switch (_printed(first)) {
      final number? => words.readerXrayMentionsFirst(times, times, number),
      null => words.readerXrayMentions(times, times),
    };

String metOnTv(ReaderStrings words, int times, Object? first) =>
    switch (_printed(first)) {
      final number? => words.readerXrayLineBook(times, times, number),
      null => words.readerXrayLineSoFar(times, times),
    };

String metInSearch(
  ReaderStrings words,
  String book,
  int times,
  Object? first,
) => switch (_printed(first)) {
  final number? when times == 1 => words.librarySearchPersonOnce(book, number),
  final number? => words.librarySearchPersonTimes(book, number, times),
  null => '$book, ${words.readerXrayLineSoFar(times, times)}',
};
