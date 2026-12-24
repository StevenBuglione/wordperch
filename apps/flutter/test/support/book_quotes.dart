import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/studio/catch_up/edition.dart';

String plainWords(String text) => text
    .replaceAll('_', '')
    .replaceAll(RegExp('[‘’]'), "'")
    .replaceAll(RegExp('[“”]'), '"')
    .replaceAll('—', '--')
    .replaceAll(RegExp(r'\s+'), ' ')
    .trim();

String fingerprint(String words) =>
    sha256.convert(utf8.encode(plainWords(words))).toString().substring(0, 16);

List<BookLine> quotesOf(CatchUpBook book) {
  final story = book.story;
  return [
    BookLine(book.page, book.chapter),
    story.lastLines,
    for (final item in [...story.open, ...story.present, ...story.path])
      item.from,
    ...story.marked,
  ];
}

Map<int, String> chaptersOf(String text, RegExp heading) {
  final body = text.split('*** END OF').first;
  final heads = heading.allMatches(body).toList();
  return {
    for (final (i, head) in heads.indexed)
      i + 1: plainWords(
        body.substring(
          head.end,
          i + 1 < heads.length ? heads[i + 1].start : body.length,
        ),
      ),
  };
}
