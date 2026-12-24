import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/story_book.dart';
import 'package:wordperch_playground/studio/a2ui/story/novel.dart';
import 'package:wordperch_playground/studio/a2ui/story/science.dart';
import 'package:wordperch_playground/studio/catch_up/chapter_end.dart';
import 'package:wordperch_playground/studio/catch_up/chat.dart';
import 'package:wordperch_playground/studio/catch_up/edition.dart';
import 'package:wordperch_playground/studio/catch_up/novel.dart';
import 'package:wordperch_playground/studio/catch_up/talks.dart';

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
    ...book == novelReturn
        ? [
            ...?spokenLines['novel'],
            wickham.from,
            wickham.settled,
            ...chatLines,
            ..._asked(novelStory),
          ]
        : [
            ...?spokenLines['science'],
            for (final kept in originLines) kept.line,
            ..._asked(scienceStory),
          ],
  ];
}

List<BookLine> _asked(StoryRow story) => [
  for (final row in storyRows(story['questions']))
    BookLine(
      row.words('passage').replaceAll(RegExp('^“|”\$'), ''),
      row.count('chapter'),
    ),
];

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
