import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/samples.dart';
import '../notebook/references.dart';
import 'conversations.dart';

class KeepAnswer extends StatefulWidget {
  const KeepAnswer(this.t, this.onSaved, {super.key});
  final Turn t;
  final VoidCallback onSaved;
  @override
  State<KeepAnswer> createState() => _KeepAnswer();
}

class _KeepAnswer extends State<KeepAnswer> {
  late final guide = widget.t.example == Example.guide;
  late final title = TextEditingController(
    text: guide ? 'Reading the tide' : 'How trust grew',
  );
  late final body = TextEditingController(
    text: guide
        ? 'The tide gives Mara a deadline. The Moon’s pull explains why the water moves.'
        : widget.t.answer,
  );
  bool full = true;
  Note? target;
  @override
  void dispose() {
    title.dispose();
    body.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final store = context.read<Conversations>();
    final source = guide ? moments[0] : moments[1];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        TextField(
          controller: title,
          style: type(24),
          decoration: const InputDecoration(labelText: 'Title'),
        ),
        gap(14),
        TextField(
          controller: body,
          minLines: 2,
          maxLines: 7,
          decoration: const InputDecoration(filled: true, labelText: 'Note'),
        ),
        if (guide)
          CheckboxListTile(
            value: full,
            title: const Text('Include interactive comparison'),
            onChanged: (v) => setState(() => full = v ?? false),
          ),
        text(
          guide
              ? 'The River Gate · Ch. 2    /    A World of Tides · Ch. 1'
              : 'The River Gate · Ch. ${source.chapter}',
          14,
          color: muted,
        ),
        DropdownButton<Note?>(
          isExpanded: true,
          value: target,
          hint: const Text('New note'),
          items: [
            const DropdownMenuItem(child: Text('New note')),
            for (final n in data.notes.where((n) => !n.dismissed))
              DropdownMenuItem(
                value: n,
                child: Text(
                  n.title.text.isEmpty ? 'Untitled' : n.title.text,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
          ],
          onChanged: (v) => setState(() => target = v),
        ),
        Wrap(
          spacing: 10,
          children: [
            action('Save', Icons.check, () {
              if (body.text.trim().isEmpty) return;
              final note =
                  target ??
                  Note(
                    title.text.trim(),
                    body.text.trim(),
                    0,
                    source.chapter,
                    source.passage,
                  );
              if (target == null) {
                data.notes.insert(0, note);
              } else {
                note.revise('${note.body.text}\n\n${title.text}\n${body.text}');
              }
              data.selected = note;
              if (guide && full) {
                note.comparison = true;
                final pages = [
                  data.original,
                  data.notes.firstWhere((n) => n.book == 3),
                ];

                unawaited(
                  note.manuscript.insert([
                    ResearchMap.of(pages, title: 'Reading the tide').block,
                  ]),
                );
              }
              store.link(note);
              Navigator.pop(context);
              widget.onSaved();
            }, primary: true),
            action('Cancel', null, () => Navigator.pop(context), flat: true),
          ],
        ),
      ],
    );
  }
}
