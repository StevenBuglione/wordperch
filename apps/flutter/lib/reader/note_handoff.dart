import 'i18n/language.dart';
import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/notebook.dart';
import '../data/notes.dart';
import '../kit.dart';
import 'annotation_editor.dart';
import 'note_history.dart';
import 'components.dart';

class Drafts extends StatefulWidget {
  const Drafts(this.notes, {super.key});
  final Annotations notes;
  @override
  State<Drafts> createState() => _Drafts();
}

class _Drafts extends State<Drafts> {
  late final notebook = Notebook(widget.notes);
  late var entries = notebook.drafts();
  void reload() => setState(() {
    entries = notebook.drafts();
  });
  Future<void> discard(String id) async {
    if (!await confirmNote(
          context,
          context.words.clientDiscardThisDraft,
          context.words.clientTheOriginalBookPassageWillStayIn,
          context.words.commonDiscard,
        ) ||
        !mounted) {
      return;
    }
    try {
      await notebook.discard(id);
      if (mounted) reload();
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => Subpage(
    context.words.clientFromYourTV,
    Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 740),
        child: Pending(entries, (items) {
          if (items.isEmpty) {
            return Notice(context.words.clientNoUnfinishedNotesFromYourTV);
          }
          return ListView.separated(
            padding: const EdgeInsets.all(22),
            itemCount: items.length,
            separatorBuilder: (_, _) => const Divider(height: 40),
            itemBuilder: (c, i) {
              final entry = items[i], draft = Annotation.fromJson(entry);
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    entry['fromDevice'] as String? ?? 'Television',
                    16,
                    color: gold,
                  ),
                  gap(12),
                  text(
                    '“${draft.quote}”',
                    23,
                    book: true,
                    lines: 5,
                    height: 1.35,
                  ),
                  gap(12),
                  if (draft.body.isNotEmpty)
                    text(draft.body, 17, color: muted, lines: 4),
                  gap(16),
                  Wrap(
                    spacing: 10,
                    children: [
                      action(
                        context.words.libraryInboxFinishNote,
                        Icons.edit_note,
                        () async {
                          if (await showPage<bool>(
                                    context,
                                    AnnotationEditor(
                                      widget.notes,
                                      draft: draft,
                                    ),
                                    location: ReaderLocation([
                                      'finish-note',
                                      draft.id,
                                    ], 'Finish note'),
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
  int chapter,
  int start,
  int end,
  String quote,
) async {
  final id = const Uuid().v4();
  if (!await confirmNote(
        context,
        context.words.clientFinishOnAnotherDevice,
        context.words.clientKeepThisPassageInNotebookUnderFrom,
        context.words.clientSendPassage,
      ) ||
      !context.mounted) {
    return;
  }
  try {
    await notebook.handOff(book, href, chapter, start, end, quote, '', id);
    if (context.mounted) {
      toast(context, context.words.clientPassageSentToNotebook);
    }
  } catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
