import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/notes.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import 'components.dart';
import 'i18n/language.dart';

class NoteComparison extends StatefulWidget {
  const NoteComparison(this.notes, this.change, {super.key});
  final Annotations notes;
  final Json change;
  @override
  State<NoteComparison> createState() => _NoteComparison();
}

class _NoteComparison extends State<NoteComparison> {
  bool saving = false;
  late Future<Annotation> synced = read();
  Future<Annotation> read() async {
    final change = widget.change;
    final entries = await widget.notes.remote(change['bookId'] as String);
    final n = entries.where((v) => v['id'] == change['id']).firstOrNull;
    if (n == null) throw const ApiFailure(404, 'note_not_found');
    return Annotation.fromJson(n);
  }

  Future<void> choose(Annotation note, bool mine) async {
    final queue = widget.notes.queue!;
    if (saving || !queue.active) return;
    setState(() => saving = true);
    try {
      await holdPage(
        context,
        () => queue.resolve(widget.change, mineAt: mine ? note.revision : null),
      );
      if (mounted) leavePage(context, true);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) => Subpage.flowing(
    context.words.notesCompareTitle,
    (context) => Pending(synced, (server) {
      final wide = displayOf(context).split;
      final mine = widget.change['body'] as String;
      Widget version(String title, String body) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          text(title, 18, color: muted, phone: PhoneText.body),
          gap(10),
          SelectionArea(
            child: Semantics(
              container: true,
              child: Text(
                body,
                style: TextStyle(
                  fontSize: onPhone(context, 17, 19),
                  height: 1.55,
                ),
              ),
            ),
          ),
        ],
      );
      final local = version(context.words.notesCompareMine, mine);
      final other = version(context.words.notesCompareSynced, server.body);
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1060),
          child: ListView(
            shrinkWrap: true,
            padding: flowInsets(
              context,
              EdgeInsets.all(onPhone(context, UiEdge.page, 24)),
            ),
            children: [
              text(
                context.words.notesCompareIntro,
                23,
                label: true,
                lines: 5,
                phone: PhoneText.lead,
              ),
              gap(25),
              if (wide)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: local),
                    const SizedBox(width: 32),
                    Expanded(child: other),
                  ],
                )
              else ...[
                local,
                gap(24),
                other,
              ],
              gap(32),
              if (saving)
                const LinearProgressIndicator()
              else
                Wrap(
                  runSpacing: 12,
                  spacing: 12,
                  children: [
                    action(
                      context.words.notesCompareKeepMine,
                      Icons.edit_outlined,
                      () => choose(server, true),
                    ),
                    action(
                      context.words.notesCompareKeepSynced,
                      Icons.cloud_done_outlined,
                      () => choose(server, false),
                    ),
                    TextButton(
                      onPressed: () => Navigator.maybePop(context),
                      child: Text(context.words.notesCompareLater),
                    ),
                  ],
                ),
            ],
          ),
        ),
      );
    }, retry: () => setState(() => synced = read())),
  );
}
