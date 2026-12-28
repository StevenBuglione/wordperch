import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';

import '../data/notebook.dart';
import '../data/notes.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/readable_text.dart';
import '../ui/spoken_barrier.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'notes/writing.dart';

Future<bool> confirmNote(
  BuildContext context,
  Worded title,
  Worded message,
  Worded ok, {
  bool? destructive,
  Worded? cancel,
}) async {
  if (destructive != null && phoneWriting(context)) {
    return writingDecision(
      context,
      title: title,
      message: message,
      accept: ok,
      cancel: cancel ?? (w) => w.commonCancel,
      destructive: destructive,
    );
  }
  return await showSpokenDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(title(c.words)),
          content: Text(message(c.words)),
          actions: [
            TextButton(
              autofocus: true,
              onPressed: () => Navigator.pop(c, false),
              child: Text(cancel?.call(c.words) ?? c.words.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(ok(c.words)),
            ),
          ],
        ),
      ) ==
      true;
}

class NoteHistory extends StatefulWidget {
  const NoteHistory(this.notes, this.original, {super.key});
  final Annotations notes;
  final Annotation original;
  @override
  State<NoteHistory> createState() => _NoteHistory();
}

class _NoteHistory extends State<NoteHistory> {
  late Future<List<Json>> versions = widget.notes.revisions(widget.original);
  bool saving = false;
  Future<void> restore(int revision) async {
    if (saving ||
        !await confirmNote(
          context,
          (w) => w.clientRestoreThisVersion,
          (w) => w.clientYourCurrentNoteWillRemainInVersion,
          (w) => w.clientRestore,
          destructive: false,
        ) ||
        !mounted) {
      return;
    }
    setState(() => saving = true);
    try {
      await holdPage(
        context,
        () => Notebook(widget.notes).restore(widget.original, revision),
      );
      if (mounted) leavePage(context, true);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) => WritingHistory(
    Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 760),
        child: Builder(
          builder: (context) => Pending(
            versions,
            (list) => ListView.separated(
              padding: flowInsets(
                context,
                EdgeInsets.all(phoneWriting(context) ? 20 : 24),
              ),
              itemCount: list.length,
              separatorBuilder: (c, _) =>
                  Divider(height: 44, color: Tones.of(c).control),
              itemBuilder: (c, i) {
                final v = list[i], number = v['revision'] as int;
                final current = number == widget.original.revision;
                final phone = phoneWriting(c), w = c.words;
                final date = DateTime.fromMillisecondsSinceEpoch(
                  (v['createdAt'] as int) * 1000,
                ).toLocal();
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      '${current ? w.notesHistoryCurrent : w.notesHistoryVersion(number)}   ·   ${MaterialLocalizations.of(c).formatMediumDate(date)}',
                      phone ? 16 : 15,
                      bold: phone,
                      color: phone
                          ? (current
                                ? GlassSurface.selection(c)
                                : Tones.of(c).secondary)
                          : gold,
                      phone: PhoneText.second,
                    ),
                    if (phone) ...[
                      if (i == 0 || list[i - 1]['quote'] != v['quote']) ...[
                        gap(14),
                        WritingQuote(v['quote'] as String),
                      ],
                    ] else ...[
                      gap(10),
                      ReadableText(
                        context.words.quoted('${v["quote"]}'),
                        style: type(
                          20,
                          book: true,
                          height: 1.4,
                          color: Tones.of(context).secondary,
                        ),
                      ),
                    ],
                    gap(14),
                    ReadableText(
                      v['body'] as String,
                      style: type(
                        phone ? 17 : 18,
                        height: phone ? 1.36 : 1.5,
                        color: Tones.of(context).ink,
                      ),
                    ),
                    if (!current && number < widget.original.revision) ...[
                      gap(16),
                      if (phone && !saving)
                        action(
                          w.notesRestoreVersion(number),
                          Icons.restore,
                          () => restore(number),
                        )
                      else
                        TextButton.icon(
                          icon: const WpGlyph(Icons.restore),
                          onPressed: saving ? null : () => restore(number),
                          label: Text(w.notesRestoreVersion(number)),
                        ),
                    ],
                  ],
                );
              },
            ),
            retry: () => setState(
              () => versions = widget.notes.revisions(widget.original),
            ),
          ),
        ),
      ),
    ),
  );
}
