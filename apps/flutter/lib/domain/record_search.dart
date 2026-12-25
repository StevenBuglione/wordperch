import 'arrival.dart';

class RecordSearch {
  const RecordSearch.words(String this.title, {this.author}) : isbn = null;
  const RecordSearch.isbn(String this.isbn) : title = null, author = null;

  final String? title, author, isbn;

  static RecordSearch? of(String typed, String author) {
    final words = typed.trim(), whose = author.trim();
    if (looksLikeIsbn(words)) {
      final number = _digits(words);
      return isIsbn(number) ? RecordSearch.isbn(number) : null;
    }
    return words.isEmpty
        ? null
        : RecordSearch.words(words, author: whose.isEmpty ? null : whose);
  }

  static bool looksLikeIsbn(String typed) =>
      RegExp(r'^[\d\s\-‐‑–]+[xX]?$').hasMatch(typed.trim()) &&
      _digits(typed).length > 8;

  static String _digits(String typed) =>
      typed.toUpperCase().replaceAll(RegExp('[^0-9X]'), '');

  static bool isIsbn(String number) {
    final digits = [
      for (final one in number.split('')) one == 'X' ? 10 : int.parse(one),
    ];
    var sum = 0;
    for (final (i, digit) in digits.indexed) {
      sum += digit * (digits.length == 10 ? 10 - i : (i.isEven ? 1 : 3));
    }
    return switch (digits.length) {
      10 => sum % 11 == 0,
      13 => !number.endsWith('X') && sum % 10 == 0,
      _ => false,
    };
  }
}

class RecordsFound {
  const RecordsFound(this.question, this.choices, {this.silent = const []});
  final String question;
  final List<BookChoice> choices;
  final List<String> silent;
}
