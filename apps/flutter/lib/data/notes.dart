import '../domain/text_anchor.dart';
import 'api.dart';

class Annotation {
  Annotation.fromJson(Json note)
    : id = note['id'] as String,
      bookId = note['bookId'] as String,
      href = note['href'] as String,
      quote = note['quote'] as String,
      body = note['body'] as String,
      start = note['start'] as int,
      end = note['end'] as int,
      chapter = note['chapter'] as int?,
      placement = note['placement'] as String?,
      revision = note['revision'] as int? ?? 1;
  final String id, bookId, href, quote, body;
  final String? placement;
  final int start, end, revision;
  final int? chapter;
  bool matches(String resource) => anchorQuote(resource, start, end) == quote;
}

class Annotations {
  const Annotations(this.api, this.reader);
  final Api api;
  final String reader;
  Future<List<Annotation>> all(String bookId) async {
    final data = await api.get(Operation.readerBookNotes, path: {'id': bookId});
    return (data['notes'] as List)
        .cast<Json>()
        .map(Annotation.fromJson)
        .toList();
  }

  Future<Annotation> create(
    String bookId, {
    required String href,
    required String text,
    required int start,
    required int end,
    required String body,
    int? chapter,
    String? id,
  }) async {
    final quote = anchorQuote(text, start, end);
    if (quote == null || quote.isEmpty) {
      throw ArgumentError('Choose a complete passage');
    }
    return Annotation.fromJson(
      await api.get(
        Operation.readerAddNote,
        path: {'id': bookId},
        reader: reader,
        body: {
          'href': href,
          'start': start,
          'end': end,
          'quote': quote,
          'body': body,
          'id': ?id,
          'chapter': ?chapter,
        },
      ),
    );
  }

  Future<Annotation> edit(Annotation original, String text) async =>
      Annotation.fromJson(
        await api.get(
          Operation.readerChangeNote,
          path: {'note': original.id},
          reader: reader,
          body: {'body': text, 'expectedRevision': original.revision},
        ),
      );
  Future<List<Json>> revisions(Annotation note) async {
    final data = await api.get(
      Operation.getNotesNoteRevisions,
      path: {'note': note.id},
    );
    return (data['revisions'] as List).cast<Json>();
  }
}
