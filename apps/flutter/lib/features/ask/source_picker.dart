import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../../books.dart';

import 'conversations.dart';

enum PickKind { books, passages, clips }

String limitOf(Session data, int id) => data.reading.finished(id)
    ? 'Finished'
    : data.reading.started(id)
    ? 'Through Chapter ${data.reading.at(id).chapter + 1}'
    : 'Book description only';

class SourcePicker extends StatefulWidget {
  const SourcePicker(this.d, this.kind, this.choose, {super.key});
  final Display d;
  final PickKind kind;
  final ValueChanged<ReadingScope> choose;
  @override
  State<SourcePicker> createState() => _Picker();
}

class _Picker extends State<SourcePicker> {
  final selected = <int>{};
  String query = '';
  bool multiple = false;
  @override
  Widget build(BuildContext context) {
    final s = context.read<AppNavigation>().data;
    final store = context.watch<Conversations>();
    final d = widget.d;
    final scope = s.scope;
    final titles = widget.kind == PickKind.books;
    final ids =
        {
              if (s.reading.lastRead case final int last) last,
              ...s.reading.alsoReading,
              ...List.generate(books.length, (i) => i),
            }
            .where(
              (i) => '${books[i].title} ${books[i].author}'
                  .toLowerCase()
                  .contains(query),
            )
            .toList();
    final clips = widget.kind == PickKind.passages
        ? [
            for (final (i, line) in excerpts.indexed)
              if (i <= s.reading.at(0).chapter)
                'The River Gate · Ch. ${i + 1} — $line',
          ]
        : [
            for (final n in s.notes)
              if (!n.dismissed && n.title.text.isNotEmpty)
                'Note · ${n.title.text}',
            ...contexts.skip(2).take(2),
          ];
    void choose(ReadingScope value) {
      Navigator.pop(context);
      widget.choose(value);
    }

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        TextField(
          onChanged: (v) => setState(() => query = v.toLowerCase().trim()),
          decoration: InputDecoration(
            prefixIcon: const Icon(Icons.search),
            hintText: titles ? 'Search title or author' : 'Find a source',
            filled: true,
            border: OutlineInputBorder(
              borderRadius: BorderRadius.circular(25),
              borderSide: BorderSide.none,
            ),
          ),
        ),
        gap(7),
        if (titles) ...[
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Flexible(
                child: action(
                  'Empty chat',
                  scope.free ? Icons.check : Icons.chat_bubble_outline,
                  () => choose(const ReadingScope.free()),
                  flat: true,
                  tv: d.couch,
                ),
              ),
              Flexible(
                child: action(
                  'My library',
                  scope.library ? Icons.check : Icons.library_books_outlined,
                  () => choose(const ReadingScope.all()),
                  flat: true,
                  tv: d.couch,
                ),
              ),
            ],
          ),
          if (ids.isEmpty) text('No matching books', 17, color: muted),
          SizedBox(
            height: (d.h * .49).clamp(134, 610),
            child: ListView.builder(
              primary: false,
              itemCount: ids.length,
              itemBuilder: (c, i) {
                final id = ids[i], b = books[id];
                final checked = multiple
                    ? selected.contains(id)
                    : scope.ids.contains(id);
                return Press(
                  b.title,
                  () {
                    if (!multiple) {
                      choose(ReadingScope.only([id]));
                      return;
                    }
                    setState(() {
                      if (!selected.remove(id)) selected.add(id);
                    });
                  },
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 6),
                    child: Row(
                      children: [
                        Jacket(id, d.couch ? 48 : 34),
                        gap(13),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              text(b.title, d.couch ? 26 : 17),
                              text(
                                '${b.author} · ${limitOf(s, id)}',
                                d.couch ? 21 : 14,
                                color: muted,
                              ),
                            ],
                          ),
                        ),
                        if (checked) const Icon(Icons.check, color: gold),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
          if (!multiple)
            action(
              'Select multiple',
              Icons.library_add_check,
              () => setState(() => multiple = true),
            )
          else
            Wrap(
              children: [
                action(
                  'Cancel',
                  null,
                  () => setState(() => multiple = false),
                  flat: true,
                ),
                if (selected.isNotEmpty)
                  action(
                    'Use ${selected.length} selected',
                    Icons.check,
                    () => choose(ReadingScope.only(selected)),
                    primary: true,
                  ),
              ],
            ),
        ] else ...[
          for (final value in clips.toSet().where(
            (v) => v.toLowerCase().contains(query),
          ))
            ToolRow(
              d,
              value,
              () => store.attach(value),
              checked: store.attachments.contains(value),
            ),
          action(
            'Done',
            Icons.check,
            () => Navigator.pop(context),
            primary: true,
          ),
        ],
      ],
    );
  }
}
