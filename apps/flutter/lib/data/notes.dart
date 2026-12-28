import 'package:uuid/uuid.dart';

import '../domain/study_forms.dart';
import '../domain/text_anchor.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show XrayEntry, XrayEntryKind;
import 'note_drafts.dart';
import 'offline/note_overlay.dart';
import 'offline/notes.dart';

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
      chapterTitle = note['chapterTitle'] as String?,
      placement = note['placement'] as String?,
      revision = note['revision'] as int? ?? 1;
  final String id, bookId, href, quote, body;
  final String? placement, chapterTitle;
  bool get anchoredHere => placement == null;
  final int start, end, revision;
  final int? chapter;
  Annotation at(int revision) => Annotation._(this, revision);
  Annotation._(Annotation note, this.revision)
    : id = note.id,
      bookId = note.bookId,
      href = note.href,
      quote = note.quote,
      body = note.body,
      start = note.start,
      end = note.end,
      chapter = note.chapter,
      chapterTitle = note.chapterTitle,
      placement = note.placement;
  bool matches(String resource) => anchorQuote(resource, start, end) == quote;
}

class Annotations {
  Annotations(this.api, this.reader);
  NoteQueue? queue;
  NoteDrafts? drafts;
  void Function(String id, Annotation? note)? onChange;
  final _recent = <String, List<Json>>{};
  final Api api;
  final String reader;
  Future<List<String>> people(String bookId) async {
    if (api.isDisplay) return const [];
    final data = await ApiCalls(api).readerXray(id: bookId, scope: 'book');
    return [
      for (final item in data.entries ?? const <XrayEntry>[])
        if (item.kind == XrayEntryKind.person) item.name_,
    ];
  }

  Future<List<Json>> remote(
    String bookId, {
    void Function(StudyForms)? onForms,
  }) async {
    final data = await api.get(Operation.readerBookNotes, path: {'id': bookId});
    onForms?.call(StudyForms.parse(data['forms']));
    return (data['notes'] as List).cast<Json>();
  }

  Future<List<Annotation>> all(
    String bookId, {
    void Function(StudyForms)? onForms,
  }) async {
    final local = queue;
    List<Json> result;
    try {
      result = await remote(bookId, onForms: onForms);
      if (local != null) {
        if (_recent.length >= 12) _recent.remove(_recent.keys.first);
        _recent[bookId] = result;
      }
    } on ApiFailure catch (e) {
      if (local == null || !e.unavailable) rethrow;
      result = _recent[bookId] ?? [];
      if (result.isEmpty && !local.waiting.any((v) => v['bookId'] == bookId)) {
        rethrow;
      }
    }
    return (local?.overBook(bookId, result) ?? result)
        .map(Annotation.fromJson)
        .toList();
  }

  Future<Json?> submit(Json op) async {
    final id = op['id'] as String;
    switch (op['kind']) {
      case 'add':
        return api.get(
          Operation.readerAddNote,
          path: {'id': op['bookId'] as String},
          reader: reader,
          body: op['input'] as Json,
        );
      case 'change':
        final changed = await api.get(
          Operation.readerChangeNote,
          path: {'note': id},
          reader: reader,
          body: {
            'body': op['body'],
            'expectedRevision': ?op['expectedRevision'],
          },
        );
        onChange?.call(id, Annotation.fromJson(changed));
        return changed;
      case 'delete':
        await api.call(
          Operation.readerDeleteNote,
          path: {'note': id},
          query: {
            if (op['expectedRevision'] case final int revision)
              'expectedRevision': '$revision',
          },
          reader: reader,
        );
        onChange?.call(id, null);
        return null;
      default:
        throw const ApiFailure(400, 'invalid_note');
    }
  }

  Future<Annotation> add(String bookId, Json input) async {
    final local = queue;
    try {
      final result = await api.get(
        Operation.readerAddNote,
        path: {'id': bookId},
        reader: reader,
        body: input,
      );
      local?.remember(result);
      return Annotation.fromJson(result);
    } on ApiFailure catch (e) {
      final closed = e.code == 'book_not_found';
      if (local == null || !closed && !retryNote(e)) rethrow;
      await local.add(bookId, input, attempted: true);
      local.local(e);
      return Annotation.fromJson({...input, 'bookId': bookId});
    }
  }

  Future<Annotation> create(
    String bookId, {
    required String href,
    required String text,
    required int start,
    required int end,
    int sectionBase = 0,
    required String body,
    int? chapter,
    String? id,
  }) async {
    final quote = anchorQuote(text, start, end);
    if (sectionBase < 0 || quote == null || quote.isEmpty) {
      throw ArgumentError('Choose a complete passage');
    }
    return add(bookId, {
      'href': href,
      'start': sectionBase + start,
      'end': sectionBase + end,
      'quote': quote,
      'body': body,
      'chapter': ?chapter,
      'id': ?id ?? (queue != null ? const Uuid().v4() : null),
    });
  }

  Future<Annotation> edit(Annotation original, String text) async {
    final local = queue;
    var conflict = false;
    ApiFailure? refused;
    if (local == null || !local.contains(original.id)) {
      try {
        final note = await submit({
          'kind': 'change',
          'id': original.id,
          'body': text,
          'expectedRevision': original.revision,
        });
        local?.remember(note!);
        return Annotation.fromJson(note!);
      } on ApiFailure catch (e) {
        conflict = e.code == 'note_changed';
        if (local == null || (!conflict && !retryNote(e))) rethrow;
        refused = e;
      }
    }
    await local.change(
      original.bookId,
      original.id,
      text,
      original.revision,
      original.body,
      conflict: conflict,
    );
    if (!conflict) local.local(refused);
    final edited = Annotation.fromJson({
      'id': original.id,
      'bookId': original.bookId,
      'body': text,
      'href': original.href,
      'chapter': original.chapter,
      'start': original.start,
      'end': original.end,
      'quote': original.quote,
      'revision': original.revision,
      'placement': original.placement,
    });
    onChange?.call(edited.id, edited);
    return edited;
  }

  Future<void> remove(Annotation original) async {
    final local = queue;
    ApiFailure? refused;
    if (local == null || !local.contains(original.id)) {
      try {
        await submit({'kind': 'delete', 'id': original.id});
        local?.forget(original.id);
        return;
      } on ApiFailure catch (e) {
        if (local == null || !retryNote(e)) rethrow;
        refused = e;
      }
    }
    await local.delete(original.bookId, original.id, original.body);
    local.local(refused);
    onChange?.call(original.id, null);
  }

  Future<List<Json>> revisions(Annotation note) async {
    final data = await api.get(
      Operation.getNotesNoteRevisions,
      path: {'note': note.id},
    );
    return (data['revisions'] as List).cast<Json>();
  }
}
