import 'package:uuid/uuid.dart';
import 'api.dart';
import 'notes.dart';
import 'discovery.dart';

typedef PageOfNotes = ({List<Json> entries, bool more});

class Notebook {
  const Notebook(this.notes);
  final Annotations notes;
  Api get api => notes.api;
  Future<PageOfNotes> page([Json? last]) async {
    final result = await api.get(
      Operation.readerNotebook,
      query: last == null
          ? {}
          : {'before': '${last["createdAt"]}', 'afterId': last['id'] as String},
    );
    final entries = items(result, 'notes');
    final more = result['more'] == true;
    if (more &&
        (entries.isEmpty ||
            entries.last['id'] == last?['id'] &&
                entries.last['createdAt'] == last?['createdAt'])) {
      throw const ApiFailure(502, 'stalled_cursor');
    }
    return (entries: entries, more: more);
  }

  Future<Annotation> restore(Annotation note, int revision) async =>
      Annotation.fromJson(
        await api.get(
          Operation.postNotesNoteRestore,
          path: {'note': note.id},
          reader: notes.reader,
          body: {'revision': revision, 'expectedRevision': note.revision},
        ),
      );
  Future<void> remove(Annotation note) async {
    await api.call(
      Operation.readerDeleteNote,
      path: {'note': note.id},
      reader: notes.reader,
    );
  }

  Future<List<Json>> drafts() async =>
      items(await api.get(Operation.getNoteDrafts), 'drafts');
  Future<void> discard(String id) async {
    await api.call(Operation.deleteNoteDraftsDraft, path: {'draft': id});
  }

  Future<Annotation> finish(Annotation draft, String body) async =>
      Annotation.fromJson(
        await api.get(
          Operation.readerAddNote,
          path: {'id': draft.bookId},
          reader: notes.reader,
          body: {
            'id': draft.id,
            'quote': draft.quote,
            'href': draft.href,
            'start': draft.start,
            'end': draft.end,
            'chapter': ?draft.chapter,
            'body': body,
          },
        ),
      );

  Future<void> handOff(
    String book,
    String href,
    int chapter,
    int start,
    int end,
    String quote,
    String body,
    String id,
  ) async {
    if (!api.isDisplay) {
      throw StateError('Only a paired display can start a handoff');
    }
    await api.call(
      Operation.postDisplayBooksIdNoteDrafts,
      path: {'id': book},
      display: notes.reader,
      body: {
        'id': id,
        'href': href,
        'start': start,
        'end': end,
        'chapter': chapter,
        'quote': quote,
        'body': body,
      },
    );
  }

  Future<List<Json>> suggestions() async =>
      items(await api.get(Operation.getNotesSuggestions), 'suggestions');
  Future<Json> accept(List<String> ids, String operation) => api.get(
    Operation.postNotesSuggestionsAccept,
    body: {'ids': ids, 'operation': operation},
  );
  Future<void> skip(String id) async {
    await api.call(
      Operation.postNotesSuggestionsSuggestionSkip,
      path: {'suggestion': id},
    );
  }

  Future<List<Json>> placements(String book) async => items(
    await api.get(Operation.getBooksIdNotesReview, path: {'id': book}),
    'reviews',
  );
  Future<void> place(String id, Json? spot) async {
    await api.call(
      spot == null
          ? Operation.postNotesNoteLeave
          : Operation.postNotesNotePlace,
      path: {'note': id},
      body: spot == null
          ? null
          : {
              for (final key in ['href', 'start', 'end']) key: spot[key],
            },
    );
  }

  Future<Json> grade(Json review, bool recalled, {String? operation}) async =>
      (await api.call(
        Operation.readerGradeCard,
        reader: notes.reader,
        display: api.isDisplay ? notes.reader : null,
        body: {
          'reviewId': review['id'],
          'revision': review['revision'],
          'recalled': recalled,
          'operationId': operation ?? const Uuid().v4(),
        },
      )).object;
}
