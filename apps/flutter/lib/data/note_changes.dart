import 'package:uuid/uuid.dart';
import '../domain/note_facts.dart';
import '../domain/proposal/validation.dart';
import 'api.dart';
import 'notebook.dart';
import 'notes.dart';
import 'offline/notes.dart' show retryNote;

/// One reader session. Proposal operations deliberately stay out of the
/// background queue. Only the reader can retry an interrupted change.
class NoteChanges {
  NoteChanges(this.notes);
  final Annotations notes;
  void checkReader() {
    if (notes.api.isDisplay) throw const ApiFailure(403, 'reader_required');
  }

  Future<Annotation?> current(String book, String id) async {
    checkReader();
    final data = (await notes.remote(
      book,
    )).where((v) => v['id'] == id && v['bookId'] == book).firstOrNull;
    return data == null ? null : Annotation.fromJson(data);
  }

  Future<Annotation> change(String id, String body, int expected) async {
    checkReader();
    return Annotation.fromJson(
      (await notes.submit({
        'kind': 'change',
        'id': id,
        'body': body,
        'expectedRevision': expected,
      }))!,
    );
  }

  Future<Annotation> create(String id, Annotation passage, String body) async {
    checkReader();
    final input = {
      'id': id,
      'body': body,
      'href': passage.href,
      'start': passage.start,
      'end': passage.end,
      'quote': passage.quote,
      'chapter': ?passage.chapter,
    };
    return Annotation.fromJson(
      (await notes.submit({
        'kind': 'add',
        'id': id,
        'bookId': passage.bookId,
        'input': input,
      }))!,
    );
  }

  Future<void> restore(Annotation current, int before) async {
    checkReader();
    await Notebook(notes).restore(current, before);
  }

  Future<void> delete(String id) async {
    checkReader();
    await notes.submit({'kind': 'delete', 'id': id});
  }
}

enum ChangeStatus { chosen, applied, conflict, waiting, refused, undone, kept }

enum ChangeMessage {
  deleted,
  anchorDeleted,
  offline,
  refused,
  undoBlocked,
  undoNewChanged,
  undoOffline,
  undoRefused,
}

typedef AppliedEdit = ({int before, Annotation saved});

class ChangeRun {
  ChangeRun(this.proposal, this.store) : edits = List.of(proposal.edits);
  final ProposedChange proposal;
  final NoteChanges store;
  final List<NoteEdit> edits;
  final done = <AppliedEdit>[];
  late final _newId = const Uuid().v4();
  Annotation? conflict, created;
  ChangeMessage? message;
  ChangeStatus status = ChangeStatus.chosen;
  bool get canUndo =>
      status == ChangeStatus.applied && (done.isNotEmpty || created != null);
  bool _retry(Object e) => e is ApiFailure && retryNote(e);
  String? get rebased => conflict == null
      ? null
      : withChange(proposal.block, proposal.value, conflict!.body);
  bool _busy = false;

  Future<void> apply() async {
    if (_busy ||
        status != ChangeStatus.chosen && status != ChangeStatus.waiting) {
      return;
    }
    _busy = true;
    message = null;
    try {
      for (final edit in edits) {
        final n = edit.original;
        if (done.any((item) => item.saved.id == n.id)) continue;
        final revision = n.note['revision'] as int;
        Annotation changed;
        try {
          changed = await store.change(n.id, edit.after, revision);
        } on ApiFailure catch (e) {
          if (e.code != 'note_changed') rethrow;
          final now = await store.current(n.source, n.id);
          if (now == null) {
            status = ChangeStatus.refused;
            message = ChangeMessage.deleted;
            return;
          }
          if (now.body != edit.after) {
            status = ChangeStatus.conflict;
            conflict = now;
            return;
          }
          // A prior attempt reached the server and lost its reply.
          changed = now;
        }
        done.add((before: revision, saved: changed));
      }
      final anchor = proposal.anchor;
      if (anchor != null && created == null) {
        final place = await store.current(anchor.source, anchor.id);
        if (place == null) {
          status = ChangeStatus.refused;
          message = ChangeMessage.anchorDeleted;
          return;
        }
        created = await store.create(_newId, place, proposal.body!);
      }
      status = ChangeStatus.applied;
    } catch (e) {
      status = _retry(e) ? ChangeStatus.waiting : ChangeStatus.refused;
      message = _retry(e) ? ChangeMessage.offline : ChangeMessage.refused;
    } finally {
      _busy = false;
    }
  }

  Future<void> resolve(bool useNewer) async {
    final now = conflict;
    if (_busy || now == null || status != ChangeStatus.conflict) return;
    if (!useNewer) {
      conflict = null;
      status = done.isEmpty ? ChangeStatus.kept : ChangeStatus.applied;
      return;
    }
    final i = edits.indexWhere((e) => e.original.id == now.id);
    final original = NoteFacts({
      ...edits[i].original.note,
      'body': now.body,
      'revision': now.revision,
    });
    edits[i] = (original: original, after: rebased!);
    conflict = null;
    status = ChangeStatus.chosen;
    await apply();
  }

  Future<void> undo() async {
    if (_busy || !canUndo) return;
    _busy = true;
    message = null;
    try {
      while (done.isNotEmpty) {
        final step = done.last;
        await store.restore(step.saved, step.before);
        done.removeLast();
      }
      final made = created;
      if (made != null) {
        final latest = await store.current(made.bookId, made.id);
        if (latest != null) {
          if (latest.revision != made.revision) {
            message = ChangeMessage.undoNewChanged;
            return;
          }
          await store.delete(made.id);
        }
        created = null;
      }
      status = ChangeStatus.undone;
    } catch (e) {
      message = e is ApiFailure && e.code == 'note_changed'
          ? ChangeMessage.undoBlocked
          : _retry(e)
          ? ChangeMessage.undoOffline
          : ChangeMessage.undoRefused;
    } finally {
      _busy = false;
    }
  }
}
