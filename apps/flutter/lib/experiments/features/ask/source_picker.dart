import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'conversations.dart';
import 'tv_book_picker.dart';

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
  late final selected = context.read<AppNavigation>().data.scope.ids.toSet();
  String query = '';
  bool multiple = false;
  Widget _shortcut(String title, IconData icon, VoidCallback onTap) => Press(
    title,
    onTap,
    Container(
      height: 54,
      padding: const EdgeInsets.symmetric(horizontal: 8),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 8,
        children: [
          WpGlyph(icon, size: 18, color: gold),
          Flexible(
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: text(title, 17, weight: FontWeight.w500),
            ),
          ),
        ],
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final s = context.read<AppNavigation>().data;
    final store = context.watch<Conversations>();
    final d = widget.d;
    final scope = s.scope;
    final titles = widget.kind == PickKind.books;
    final current = {
      ...scope.ids,
      if (s.reading.lastRead case final int last) last,
      ...s.reading.alsoReading,
    };
    final ids = {...current, ...List.generate(books.length, (i) => i)}
        .where(
          (i) => '${books[i].title} ${books[i].author}'.toLowerCase().contains(
            query,
          ),
        )
        .toList();
    void choose(ReadingScope value) {
      Navigator.pop(context);
      widget.choose(value);
    }

    void pick(int id) {
      if (!multiple) return choose(ReadingScope.only([id]));
      setState(() {
        if (!selected.remove(id)) selected.add(id);
      });
    }

    final label = !multiple
        ? 'Select multiple'
        : switch (selected.length) {
            0 => 'Select one book',
            1 => 'Use this book',
            _ => 'Use ${selected.length} books',
          };
    void apply() {
      if (multiple && selected.isNotEmpty) {
        choose(ReadingScope.only(selected.toList()..sort()));
      } else {
        setState(() => multiple = !multiple);
      }
    }

    if (d.couch && titles) {
      return TvBookPicker(
        display: d,
        booksInOrder: ids,
        selected: selected,
        label: label,
        choose: choose,
        pick: pick,
        apply: apply,
        limit: (id) => limitOf(s, id),
      );
    }
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        TextField(
          onChanged: (v) => setState(() => query = v.toLowerCase().trim()),
          decoration: InputDecoration(
            prefixIcon: const WpGlyph(Icons.search),
            hintText: switch (widget.kind) {
              PickKind.books => 'Search title or author',
              PickKind.passages => 'Search passages',
              PickKind.clips => 'Search notes & highlights',
            },
            filled: true,
            fillColor: const Color(0x14ffffff),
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
                child: _shortcut(
                  'No book',
                  scope.free ? Icons.check : Icons.chat_bubble_outline,
                  () => choose(const ReadingScope.free()),
                ),
              ),
              Flexible(
                child: _shortcut(
                  'My library',
                  scope.library ? Icons.check : Icons.library_books_outlined,
                  () => choose(const ReadingScope.all()),
                ),
              ),
            ],
          ),
          if (ids.isEmpty) text('No matching books', 17, color: muted),
          SizedBox(
            height: d.split
                ? (d.h -
                          d.top -
                          d.bottom -
                          262 -
                          MediaQuery.viewInsetsOf(context).bottom)
                      .clamp(132.0, 518.0)
                : (d.h * .49).clamp(134, 610),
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
                  () => pick(id),
                  Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 8,
                      vertical: 8,
                    ),
                    child: Row(
                      children: [
                        Jacket(id, d.couch ? 48 : 34),
                        gap(13),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              text(
                                b.title,
                                d.couch ? 26 : 17,
                                weight: FontWeight.w500,
                              ),
                              text(
                                '${b.author} · ${limitOf(s, id)}',
                                d.couch ? 21 : 14,
                                color: muted,
                              ),
                            ],
                          ),
                        ),
                        if (checked) const WpGlyph(Icons.check, color: gold),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
          gap(8),
          action(label, null, apply, primary: multiple && selected.isNotEmpty),
        ] else if (widget.kind == PickKind.passages)
          _Passages(current, query)
        else ...[
          for (final value in {
            for (final n in s.notes)
              if (!n.dismissed && n.title.text.isNotEmpty)
                'Note · ${n.title.text}',
            ...contexts.skip(2).take(2),
          }.where((v) => v.toLowerCase().contains(query)))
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

class _Passages extends StatelessWidget {
  const _Passages(this.current, this.query);
  final Set<int> current;
  final String query;

  @override
  Widget build(BuildContext context) {
    final reading = context.read<AppNavigation>().data.reading;
    final store = context.watch<Conversations>();
    final excerpts = <String, String>{};
    for (final id in current) {
      if (!reading.started(id) && !reading.finished(id)) continue;
      final title = '${books[id].title} · Ch. ${reading.at(id).chapter + 1}';
      final sample = books[id].line;
      if ('$title $sample'.toLowerCase().contains(query)) {
        excerpts[title] = sample;
      }
    }
    if (excerpts.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(20),
        child: text('No matches', 17, color: muted),
      );
    }
    return Column(
      children: [
        for (final clip in excerpts.entries) ...[
          Press(
            clip.key,
            () {
              if (!store.attachments.contains(clip.key)) store.attach(clip.key);
              Navigator.pop(context);
            },
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 13),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(clip.key, 18),
                        gap(4),
                        text(clip.value, 15, color: muted, lines: 3),
                      ],
                    ),
                  ),
                  if (store.attachments.contains(clip.key))
                    const WpGlyph(Icons.check, color: gold),
                ],
              ),
            ),
          ),
          const Divider(height: 1, color: glass),
        ],
      ],
    );
  }
}
