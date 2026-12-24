import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/note_changes.dart';
import '../../domain/proposal/local.dart';
import '../components.dart';
import '../library_session.dart';
import '../notebook_index.dart';
import 'proposal/page.dart';

mixin NotesChoosing<T extends StatefulWidget> on State<T> {
  NotebookIndex get index;
  LibrarySession get session;
  bool get display => session.api.isDisplay;
  set expanded(bool value);
  Future<void> route(Json n, {bool ask, String? question, BuildContext? from});

  Set<String>? chosen;
  void choose(Json item) {
    final n = index.catalog.byId[item['id']];
    final selection = chosen;
    if (selection == null || n == null || !selectable(n)) return;
    setState(() {
      if (!selection.remove(n.id)) selection.add(n.id);
    });
  }

  Future<void> suggest() async {
    final ids = chosen;
    if (display || displayOf(context).couch || ids == null || ids.isEmpty) {
      return;
    }
    final selection = NoteSelection(
      ids.map((id) => index.catalog.byId[id]).nonNulls,
      index.catalog,
    );
    if (selection.notes.isEmpty) {
      setState(() => chosen = null);
      return;
    }
    setState(() => chosen = null);
    var attempted = false;
    await showPage<bool>(
      context,
      Builder(
        builder: (c) => ProposalPage(
          selection,
          NoteChanges(session.notes),
          (n) => route(n, from: c),
          onRun: () => attempted = true,
        ),
      ),
    );
    if (attempted && mounted) session.refresh();
  }

  void startWith(Json entry) {
    final note = index.catalog.byId[entry['id']];
    if (note == null || !selectable(note)) return;
    setState(() {
      chosen = {note.id};
      expanded = false;
    });
  }
}
