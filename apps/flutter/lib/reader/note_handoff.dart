import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';

import '../data/notebook.dart';
import '../data/notes.dart';
import '../domain/study_entry.dart';
import '../kit.dart';
import '../speech/dictation.dart';
import '../ui/spoken_barrier.dart';
import 'annotation_editor.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'note_history.dart';
import 'notes/writing.dart';
import 'tv_note.dart';

class Drafts extends StatefulWidget {
  const Drafts(this.notes, {super.key});
  final Annotations notes;
  @override
  State<Drafts> createState() => _Drafts();
}

class _Drafts extends State<Drafts> {
  late final notebook = Notebook(widget.notes);
  late Future<List<Json>> entries = notebook.drafts();
  void reload() => setState(() {
    entries = notebook.drafts();
  });
  Future<void> discard(String id) async {
    if (!await confirmNote(
          context,
          (w) => w.clientDiscardThisDraft,
          (w) => w.clientTheOriginalBookPassageWillStayIn,
          (w) => w.commonDiscard,
          destructive: true,
        ) ||
        !mounted) {
      return;
    }
    try {
      await notebook.discard(id);
      if (mounted) reload();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => Subpage.flowing(
    (w) => w.clientFromYourTV,
    (context) => Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 740),
        child: Pending(entries, (items) {
          if (items.isEmpty) {
            return Notice(context.words.clientNoUnfinishedNotesFromYourTV);
          }
          return ListView.separated(
            padding: flowInsets(
              context,
              EdgeInsets.all(onPhone(context, UiEdge.page, 22)),
            ),
            itemCount: items.length,
            separatorBuilder: (_, _) => const Divider(height: 40),
            itemBuilder: (c, i) {
              final entry = items[i], draft = Annotation.fromJson(entry);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    entry['fromDevice'] as String? ??
                        context.words.notesFromTelevision,
                    16,
                    color: gold,
                    phone: PhoneText.body,
                  ),
                  gap(12),
                  text(
                    context.words.quoted(draft.quote),
                    23,
                    book: true,
                    lines: 5,
                    height: 1.35,
                    phone: PhoneText.lead,
                  ),
                  gap(12),
                  if (draft.body.isNotEmpty)
                    text(notePiece(draft.body), 17, color: muted, lines: 4),
                  gap(16),
                  Wrap(
                    spacing: 10,
                    children: [
                      action(
                        context.words.libraryInboxFinishNote,
                        Icons.edit_note,
                        () async {
                          if (await showWriting(
                                    context,
                                    AnnotationEditor(
                                      widget.notes,
                                      draft: draft,
                                    ),
                                    location: ReaderLocation([
                                      'finish-note',
                                      draft.id,
                                    ]),
                                  ) ==
                                  true &&
                              mounted) {
                            reload();
                          }
                        },
                        primary: true,
                      ),
                      action(
                        context.words.commonDiscard,
                        Icons.delete_outline,
                        () => discard(draft.id),
                        flat: true,
                      ),
                    ],
                  ),
                ],
              );
            },
          );
        }, retry: reload),
      ),
    ),
  );
}

Future<void> handOff(
  BuildContext context,
  Notebook notebook,
  String book,
  String href,
  int? chapter,
  int start,
  String quote, {
  bool speak = false,
  ValueChanged<String>? handed,
}) async {
  final reply = await showSpokenDialog<String>(
    context: context,
    barrierDismissible: false,
    builder: (_) => TvNote(
      notebook,
      book,
      href,
      chapter,
      start,
      quote,
      speech: speak ? Dictation() : null,
      handed: handed,
    ),
  );
  if (reply != null && context.mounted) toast(context, reply);
}
