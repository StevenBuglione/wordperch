import 'package:flutter/material.dart';
import 'package:wordperch_playground/data/api.dart';

import '../data/notebook.dart';
import '../data/notes.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';

Future<bool> confirmNote(
  BuildContext context,
  String title,
  String message,
  String ok,
) async =>
    await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text(title),
        content: Text(message),
        actions: [
          TextButton(
            autofocus: true,
            onPressed: () => Navigator.pop(c, false),
            child: Text(context.words.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(ok),
          ),
        ],
      ),
    ) ==
    true;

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
          context.words.clientRestoreThisVersion,
          context.words.clientYourCurrentNoteWillRemainInVersion,
          context.words.clientRestore,
        ) ||
        !mounted) {
      return;
    }
    setState(() => saving = true);
    try {
      await Notebook(widget.notes).restore(widget.original, revision);
      if (mounted) Navigator.pop(context, true);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) => Subpage(
    context.words.clientVersionHistory,
    Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 760),
        child: Pending(
          versions,
          (list) => ListView.separated(
            padding: const EdgeInsets.all(24),
            itemCount: list.length,
            separatorBuilder: (_, _) => const Divider(height: 40),
            itemBuilder: (c, i) {
              final v = list[i], number = v['revision'] as int;
              final current = number == widget.original.revision;
              final date = DateTime.fromMillisecondsSinceEpoch(
                (v['createdAt'] as int) * 1000,
              ).toLocal();
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    '${current ? "Current" : "Version $number"}   ·   ${MaterialLocalizations.of(c).formatMediumDate(date)}',
                    15,
                    color: gold,
                  ),
                  gap(10),
                  SelectableText(
                    '“${v["quote"]}”',
                    style: type(
                      20,
                      book: true,
                      height: 1.4,
                      color: Tones.of(context).secondary,
                    ),
                  ),
                  gap(10),
                  SelectableText(
                    v['body'] as String,
                    style: type(18, height: 1.5, color: Tones.of(context).ink),
                  ),
                  if (!current && number < widget.original.revision) ...[
                    gap(16),
                    TextButton.icon(
                      icon: const WpGlyph(Icons.restore),
                      onPressed: saving ? null : () => restore(number),
                      label: Text('Restore version $number'),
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
  );
}
