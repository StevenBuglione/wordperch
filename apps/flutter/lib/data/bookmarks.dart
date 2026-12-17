import '../domain/text_anchor.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

typedef Bookmark = ReaderBookmark;

String bookmarkExcerpt(String text, int offset) {
  if (!validOffsets(text, offset, offset)) {
    throw const ApiFailure(409, 'invalid_anchor');
  }
  var end = (offset + 160).clamp(0, text.length);
  if (!validOffsets(text, offset, end)) end--;
  final snippet = text.substring(offset, end).trim();
  if (snippet.isNotEmpty) return snippet;
  var start = (offset - 160).clamp(0, text.length);
  if (!validOffsets(text, start, offset)) start++;
  final prior = text.substring(start, offset).trim();
  return prior.isEmpty ? 'End of chapter' : prior;
}

class Bookmarks {
  const Bookmarks(this.api, this.book);
  final Api api;
  final String book;
  Future<List<Bookmark>> list() async =>
      (await ApiCalls(api).readerBookmarks(id: book)).bookmarks;

  Future<Bookmark> add(String href, int offset, String text) =>
      addExcerpt(href, offset, bookmarkExcerpt(text, offset));
  Future<Bookmark> addExcerpt(String href, int offset, String excerpt) =>
      ApiCalls(api).readerAddBookmark(
        id: book,
        body: ReaderBookmarkInput(href: href, offset: offset, excerpt: excerpt),
      );
  Future<void> remove(Bookmark mark) =>
      ApiCalls(api).readerDeleteBookmark(bookmark: mark.id);
}
