import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_title.dart';

void main() {
  const english = ReaderStrings('en');
  const spanish = ReaderStrings('es');
  String named(String hash, ReaderStrings w) =>
      pageTitle(ReaderLocation.parse(hash), w);

  test('every kind of page has a name in both languages', () {
    for (final hash in [
      '#/setup',
      '#/signin',
      '#/admin',
      '#/library',
      '#/search/lantern',
      '#/notebook',
      '#/highlights',
      '#/book/lantern',
      '#/reader/lantern',
      '#/finished/lantern',
      '#/authors',
      '#/series',
      '#/shelf/upnext',
      '#/shelf/author/ann',
      '#/chats',
      '#/ask',
      '#/remote/tv',
      '#/inbox',
      '#/films',
      '#/films/history',
      '#/export',
      '#/note-suggestions',
      '#/place-notes/lantern',
      '#/finish-note/draft',
      '#/note-history/note',
      '#/settings',
      '#/settings/fonts',
    ]) {
      expect(named(hash, english), isNotEmpty, reason: hash);
      expect(named(hash, spanish), isNotEmpty, reason: hash);
    }
    expect(named('#/films/history', spanish), spanish.watchHistory);
    expect(named('#/settings/fonts', spanish), spanish.settingsFonts);
    expect(named('#/', english), isEmpty);
  });

  test('a page keeps its own name', () {
    expect(named('#/shelf/shelf/sea/By the sea', spanish), 'By the sea');
    expect(
      pageTitle(const ReaderLocation(['book', 'x'], 'The Lantern'), spanish),
      'The Lantern',
    );
  });
}
