import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_sheet.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../keeps_draft.dart';
import '../library_session.dart';

Future<void> showTvNote(
  BuildContext context,
  LibrarySession session,
  RemoteNow anchor,
) => showReaderSheet<void>(
  context: context,
  rounded: true,
  timing: SheetMotion.form,
  backgroundColor: Tones.of(context).raised,
  constraints: const BoxConstraints(maxWidth: 540),
  builder: (_) => TvPassageNote(session, anchor),
);

class TvPassageNote extends StatefulWidget {
  const TvPassageNote(this.session, this.anchor, {super.key});
  final LibrarySession session;
  final RemoteNow anchor;
  @override
  State<TvPassageNote> createState() => _TvPassageNoteState();
}

class _TvPassageNoteState extends State<TvPassageNote> {
  final _note = TextEditingController();
  bool _saving = false;

  @override
  void dispose() {
    _note.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    if (_saving || _note.text.trim().isEmpty) return;
    setState(() => _saving = true);
    final notes = widget.session.notes, w = context.words;
    try {
      final saved = await holdPage(
        context,
        () => widget.anchor.note(notes, _note.text),
      );
      if (!mounted) return;
      Haptics.success();
      toast(
        context,
        notes.queue?.contains(saved.id) == true
            ? w.readerNoteSavedOnDevice
            : w.tvRemoteNoteSaved,
      );
      leavePage(context);
    } on Object catch (e) {
      if (!mounted) return;
      toast(context, humanError(e));
      setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    return KeepsDraft(
      [_note],
      busy: _saving,
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          20,
          20,
          20,
          20 +
              MediaQuery.viewInsetsOf(context).bottom +
              MediaQuery.viewPaddingOf(context).bottom,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              widget.anchor.passage!,
              17,
              book: true,
              lines: 4,
              height: 1.45,
            ),
            gap(16),
            TextField(
              key: const ValueKey('remote-note'),
              controller: _note,
              autofocus: true,
              minLines: 3,
              maxLines: 6,
              style: type(17, color: tones.ink),
              decoration: InputDecoration(hintText: w.tvRemoteNoteHint),
            ),
            gap(8),
            text(w.tvRemoteNotePinned, 13, color: tones.secondary),
            gap(16),
            ListenableBuilder(
              listenable: _note,
              builder: (context, _) => FilledButton(
                onPressed: _saving || _note.text.trim().isEmpty ? null : _save,
                child: Text(w.readerSaveNote),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
