import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../annotation_editor.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_history.dart';
import '../note_list.dart';
import '../notebook_index.dart';
import '../study/note_tabs.dart';
import 'writing.dart';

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
    final restored = await showWriting(
      context,
      NoteHistory(notes, original),
      history: true,
    );
    if (restored == true && context.mounted) session.refresh();
    return null;
  }
  final saved = await showWriting(
    context,
    AnnotationEditor(
      notes,
      forms: index.forms,
      topics: index.catalog.tags,
      original: original,
      wrap: phoneWriting(context)
          ? null
          : (child) => NoteTabs(session, {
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
                  child: text(
                    context.words.appTabNotes,
                    26,
                    label: true,
                    phone: PhoneText.heading,
                  ),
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
                        leavePage(c, false);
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
