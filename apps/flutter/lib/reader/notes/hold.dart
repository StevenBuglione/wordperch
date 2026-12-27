import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/note_facts.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/lifted_menu.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../notebook_index.dart';

typedef NoteDeeds = ({
  ValueChanged<bool>? pin,
  VoidCallback? history,
  VoidCallback? edit,
  VoidCallback? read,
  VoidCallback? select,
});

typedef NoteHold = NoteDeeds? Function(Json note);

String readNoteLabel(ReaderStrings w, NoteFacts note) => note.unplaced
    ? w.notesPlaceIt
    : note.elsewhere || note.note['href'] == null
    ? w.notesOpenBook
    : w.notesReadPassage;

Future<void> pinNote(
  BuildContext context,
  NotebookIndex index,
  String id, {
  required bool pinned,
}) async {
  Haptics.set();
  try {
    await index.pin(id, pinned: pinned);
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}

Future<void> holdNote(
  BuildContext context,
  NoteFacts note,
  NoteDeeds deeds, {
  required bool pinned,
  required Widget lifted,
}) async {
  final w = context.words;
  final chosen = await showLiftedMenu<VoidCallback>(
    context,
    dismiss: w.commonClose,
    lifted: lifted,
    ground: Tones.of(context).canvas,
    room: const EdgeInsets.symmetric(horizontal: 9),
    items: [
      if (deeds.pin case final pin?)
        GlassMenuItem(
          () => pin(!pinned),
          pinned ? w.notesUnpin : w.notesPin,
          pinned ? Icons.bookmark : Icons.bookmark_add_outlined,
        ),
      if (deeds.history case final history?)
        GlassMenuItem(history, w.notesHistory, Icons.history),
      if (deeds.edit case final edit?)
        GlassMenuItem(edit, w.notesEditNote, Icons.edit_outlined),
      if (deeds.read case final read?)
        GlassMenuItem(read, readNoteLabel(w, note), Icons.menu_book_outlined),
      if (deeds.select case final select?) ...[
        null,
        GlassMenuItem(select, w.notesSelect, Icons.check_circle_outline),
      ],
    ],
  );
  if (context.mounted) chosen?.call();
}

Future<void> holdPassage(
  BuildContext context,
  String quote, {
  required VoidCallback? open,
  required Widget lifted,
}) async {
  final w = context.words;
  final chosen = await showLiftedMenu<VoidCallback>(
    context,
    dismiss: w.commonClose,
    lifted: lifted,
    ground: Tones.of(context).canvas,
    room: EdgeInsets.zero,
    items: [
      if (open != null)
        GlassMenuItem(open, w.notesReadPassage, Icons.menu_book_outlined),
      GlassMenuItem(
        () => unawaited(Clipboard.setData(ClipboardData(text: quote))),
        w.settingsCopy,
        Icons.copy_outlined,
      ),
    ],
  );
  if (context.mounted) chosen?.call();
}
