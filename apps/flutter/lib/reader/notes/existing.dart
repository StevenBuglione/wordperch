import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../annotation_editor.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notebook_index.dart';
import '../note_list.dart';
import '../note_history.dart';
import '../study/note_tabs.dart';

/// Re-resolve a shortcut against the current revision before opening it.
/// The sidebar can request a second note only after confirming the draft.
Future<Json?> editExistingNote(
  BuildContext context,
  LibrarySession session,
  NotebookIndex index,
  Json item, {
  SavedTarget? expected,
  required bool history,
}) async {
  Json? next;
  final notes = session.notes;
  final latest = await notes.all(item['bookId'] as String);
  if (!context.mounted) return null;
  final original = latest.where((n) => n.id == item['id']).firstOrNull;
  if (expected != null &&
      (original == null ||
          original.revision != expected.revision ||
          original.bookId != expected.book)) {
    toast(context, context.words.notesSavedNoteGone);
    session.refresh();
    return null;
  }
  if (original == null) {
    session.refresh();
    return null;
  }
  if (history) {
    final restored = await showPage<bool>(
      context,
      NoteHistory(notes, original),
    );
    if (restored == true && context.mounted) session.refresh();
    return null;
  }
  final saved = await showPage<bool>(
    context,
    AnnotationEditor(
      notes,
      forms: index.forms,
      topics: index.catalog.tags,
      original: original,
      wrap: (child) => NoteTabs(session, {
        ...item,
        'revision': original.revision,
        'quote': original.quote,
        'body': original.body,
        'href': '${original.href}#${original.start}',
        'placement': original.placement,
      }, child),
      sidebar: (confirm) => Scaffold(
        backgroundColor: Tones.of(context).raised,
        body: SafeArea(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.all(18),
                  child: text(context.words.appTabNotes, 26, book: true),
                ),
                Expanded(
                  child: ListenableBuilder(
                    listenable: index,
                    builder: (c, _) => NoteList(
                      index,
                      (other) async {
                        if (other['id'] == item['id'] ||
                            !await confirm() ||
                            !c.mounted) {
                          return;
                        }
                        next = other;
                        Navigator.pop(c, false);
                      },
                      selected: item,
                      compact: true,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
  if (saved == true &&
      context.mounted &&
      notes.queue?.contains(original.id) != true) {
    session.refresh();
  }

  return next;
}
