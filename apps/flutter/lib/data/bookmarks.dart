import '../domain/text_anchor.dart';
import 'api.dart';

class Bookmark {
  Bookmark.fromJson(Json json)
    : id = json['id'] as String,
      href = json['href'] as String,
      offset = json['offset'] as int,
      excerpt = json['excerpt'] as String;
  final String id, href, excerpt;
  final int offset;
}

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
  Future<List<Bookmark>> list() async {
    final json = await api.get(Operation.readerBookmarks, path: {'id': book});
    return (json['bookmarks'] as List)
        .cast<Json>()
        .map(Bookmark.fromJson)
        .toList();
  }

  Future<Bookmark> add(String href, int offset, String text) =>
      addExcerpt(href, offset, bookmarkExcerpt(text, offset));
  Future<Bookmark> addExcerpt(String href, int offset, String excerpt) async =>
      Bookmark.fromJson(
        await api.get(
          Operation.readerAddBookmark,
          path: {'id': book},
          body: {'href': href, 'offset': offset, 'excerpt': excerpt},
        ),
      );
  Future<void> remove(Bookmark mark) async {
    await api.call(Operation.readerDeleteBookmark, path: {'bookmark': mark.id});
  }
}
