import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/thinking.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/thinking/words.dart';

const english = [
  'Reading chapter 4',
  'Read chapter 4',
  'Searching the book',
  'Searched the book',
  'Searching the book for “the map”',
  'Searched the book for “the map”',
  'Looking at the chapters',
  'Looked at the chapters',
  'Looking up Mara',
  'Looked up Mara',
  'Going over chapter 2',
  'Went over chapter 2',
  'Going over chapters 2 to 5',
  'Went over chapters 2 to 5',
  'Going over the book so far',
  'Went over the book so far',
  'Going over the book from chapter 2',
  'Going over the book up to chapter 5',
  'Looking through your library',
  'Looked through your library',
  'Looking through your other chats',
  'Looked through your other chats',
  'Reading your notes',
  'Read your notes',
  'Reading back over this chat',
  'Read back over this chat',
  'Keeping something for next time',
  'Kept something for next time',
  'Forgetting what you asked',
  'Forgot what you asked',
  'Reading the passage',
  'Read the passage',
  "You haven't read that far yet",
  'You keep this book private from AI',
  'This chat is about one book only',
  'AI is turned off for you on this server',
  "That looks private, so it wasn't kept",
  "You didn't ask to forget anything",
  "You didn't ask for that",
  'This answer has used all its lookups',
  'Not finished',
  'No matches',
  '1 match',
  '12 matches',
  'Not met yet',
  '3 mentions',
  '2 notes',
  'Looking at your helpers',
  'Looked at your helpers',
  'Looking at one of your helpers',
  'Looked at one of your helpers',
  'Working out a change to your helper',
  'Worked out a change to your helper',
  'Looking up a name',
  'Looked up a name',
  'The passage on screen',
  'Read',
  'Written',
  'Changed',
  'Undone',
  'Undone, except what you changed since',
  'Kept',
  'Removed',
  'Left as it was',
  'Waits for your Keep',
  "Kept for this book's chats",
  "Kept for this project's chats",
  "Forgotten for this book's chats",
  "Forgotten for this project's chats",
  '1 book',
  '1,200 books',
  '3 pages',
  '2 helpers',
  '12 chapters',
  'Chapter 4',
  'Chapter 4 of 20',
  'Chapters 2–4',
  'Its outline',
  'Outline of chapter 3',
  'Outline of prologue',
  '1 part',
  '5 parts read',
  '1,204 words',
  'Sent your message to Sample',
  'Sent your notes to Sample',
  'Sent the book’s details to Sample',
  'Sent 1 passage to Sample',
  'Sent 3 passages to Sample',
  'Read 3 passages',
  'Read 2 notes',
  'Read 1 passage and 2 notes',
  'Looking it up',
  "That book isn't open in this project",
  'It uses a book you keep private from AI',
  'Helpers are turned off for you on this server',
  "You didn't ask for a helper to change",
  'Looking at how your notes are kept',
  'Looking through your notebook',
  'Reading a page of your notebook',
  'Reading a chapter',
  'Drawing a picture',
  'Drew a picture',
  'Changing the picture',
  'Changed the picture',
  'Pointing at something',
  'Pointed at something',
  'Asking you something',
  'Asked you something',
  'Going on with the book',
  'Went on with the book',
  'Ending the conversation',
  'Ended the conversation',
  'Going back',
  'Went back',
  'Going forward',
  'Went forward',
  'Going to a chapter',
  'Went to a chapter',
  'Going back to your place',
  'Went back to your place',
  'Pausing the reading',
  'Paused the reading',
  'Starting to read aloud',
  'Started reading aloud',
  'Bookmarking the passage',
  'Bookmarked the passage',
  'Writing a note',
  'Wrote a note',
  'Asked you first',
  'Not confirmed yet',
  'Saved',
  'Already there',
  'Nowhere further to go',
  'Done',
  'Done, in chapter 4',
  'Done, in The Ferry',
];

void main() {
  final en = const ReaderStrings('en');
  final es = const ReaderStrings('es');

  test('every line the server writes has Spanish words', () {
    for (final line in english) {
      expect(es.said(line), isNot(line), reason: line);
    }
  });

  test('everything done in the book for the reader has Spanish words', () {
    const crates = '../../crates';
    final titles = [
      for (final m in RegExp(
        r'act\(\s*"\w+",\s*"([^"]+)"',
      ).allMatches(File('$crates/mcp/src/tools/acts.rs').readAsStringSync()))
        m[1]!,
    ];
    expect(titles, hasLength(9));
    final source = File(
      '$crates/http/src/api/mcp/tools/acts.rs',
    ).readAsStringSync();
    final told = source.substring(
      source.indexOf('fn told('),
      source.indexOf('\n}\n', source.indexOf('fn told(')),
    );
    final results = [
      for (final m in RegExp(r'"([A-Z][^"]*)"').allMatches(told))
        m[1]!.replaceAll(RegExp(r'\{\w+\}'), '4'),
    ];
    expect(results, hasLength(10));
    for (final line in [...titles, ...results]) {
      expect(es.said(line), isNot(line), reason: line);
    }
    expect(en.said('Return to their place'), 'Go back to your place');
    expect(es.said('Done, in Emma'), 'Hecho, en Emma');
  });

  test('names and numbers carry over', () {
    expect(en.said('Looking up Mara'), contains('Mara'));
    expect(es.said('Searched the book for “the map”'), contains('the map'));
    expect(es.said('12 matches'), contains('12'));
  });

  test('a line this app does not know is shown as sent', () {
    expect(es.said('Weighing the anchor'), 'Weighing the anchor');
  });

  test('a long wait is told in minutes', () {
    final thinking = Thinking(
      [Thought('Hm.', summary: false)],
      state: ThinkingState.done,
      seconds: 72,
    );
    expect(en.settled(thinking), 'Thought for 1:12');
    expect(
      en.settled(thinking, aloud: true),
      'Thought for 1 minute 12 seconds',
    );
  });

  test('a failed look is told in plain words, not the model’s', () {
    final step = ThinkingStep.read(const {
      'callId': 'c1',
      'tool': 'get_chapter',
      'label': 'Reading chapter 10',
      'state': 'failed',
      'result':
          "That chapter or offset doesn't exist in what the reader has read",
    })!;
    expect(const ReaderStrings('en').foundBy(step), 'That didn’t work');
    expect(const ReaderStrings('es').foundBy(step), 'No funcionó');
  });
}
