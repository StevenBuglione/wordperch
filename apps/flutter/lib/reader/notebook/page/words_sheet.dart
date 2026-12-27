import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../../kit.dart';
import '../../i18n/language.dart';
import '../../keeps_draft.dart';
import 'sheet.dart';

Future<PageBlock?> changeWords(BuildContext context, PageBlock block) =>
    showNotesSheet<PageBlock>(context, (_) => _WordsSheet(block));

Future<String?> writeAnswer(BuildContext context, PageBlock block) =>
    showNotesSheet<String>(context, (_) => _AnswerSheet(block));

class _WordsSheet extends StatefulWidget {
  const _WordsSheet(this.block);
  final PageBlock block;

  @override
  State<_WordsSheet> createState() => _WordsSheetState();
}

class _WordsSheetState extends State<_WordsSheet> {
  late final words = pictureWords(widget.block);
  late final cells = widget.block.kind == LineKind.table
      ? tableCells(widget.block)
      : const <List<String>>[];
  late final fields = [
    for (final word in words) TextEditingController(text: word.text),
    for (final row in cells)
      for (final cell in row) TextEditingController(text: cell),
    if (words.isEmpty && cells.isEmpty)
      TextEditingController(text: widget.block.text),
  ];

  @override
  void dispose() {
    for (final field in fields) {
      field.dispose();
    }
    super.dispose();
  }

  void _done() {
    final PageBlock next;
    if (words.isNotEmpty) {
      next = withPictureWords(widget.block, {
        for (final (i, field) in fields.indexed) i: field.text.trim(),
      });
    } else if (cells.isNotEmpty) {
      var at = 0;
      next = withCells(widget.block, [
        for (final row in cells)
          [for (final _ in row) fields[at++].text.trim()],
      ]);
    } else {
      next = widget.block.written(fields.single.text.trim());
    }
    Navigator.of(context).pop(next);
  }

  String _label(BuildContext context, int i) {
    final w = context.words;
    if (words.isNotEmpty) {
      return switch (words[i].role) {
        WordRole.title => w.pagesWordTitle,
        WordRole.name => w.pagesWordName,
        WordRole.detail || WordRole.line => w.pagesWordLine,
        WordRole.link => w.pagesWordLink,
      };
    }
    if (cells.isEmpty) return w.pagesWordLine;
    var left = i;
    for (final (row, line) in cells.indexed) {
      if (left < line.length) {
        return row == 0
            ? w.pagesWordColumn(left + 1)
            : '${cells.first.elementAtOrNull(left) ?? ''}, ${line.first}';
      }
      left -= line.length;
    }
    return w.pagesWordLine;
  }

  @override
  Widget build(BuildContext context) => KeepsDraft(
    fields,
    child: NotesSheet(
      title: context.words.pagesChangeWords,
      done: _done,
      doneLabel: context.words.commonDone,
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(18, 6, 18, 0),
          sliver: SliverList.separated(
            itemCount: fields.length,
            separatorBuilder: (_, _) => gap(14),
            itemBuilder: (context, i) =>
                SheetField(fields[i], label: _label(context, i), most: 400),
          ),
        ),
      ],
    ),
  );
}

class _AnswerSheet extends StatefulWidget {
  const _AnswerSheet(this.block);
  final PageBlock block;

  @override
  State<_AnswerSheet> createState() => _AnswerSheetState();
}

class _AnswerSheetState extends State<_AnswerSheet> {
  late final field = TextEditingController(text: widget.block.answer);

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => KeepsDraft(
    [field],
    child: NotesSheet(
      title: context.words.pagesAnswerTitle,
      done: () => Navigator.of(context).pop(field.text.trim()),
      doneLabel: context.words.commonDone,
      slivers: [
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(UiEdge.page, 2, UiEdge.page, 18),
          sliver: SliverToBoxAdapter(
            child: text(
              widget.block.text,
              22,
              label: true,
              height: 1.16,
              heading: true,
            ),
          ),
        ),
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: 18),
          sliver: SliverToBoxAdapter(
            child: SheetField(
              field,
              hint: context.words.pagesHintAnswer,
              first: true,
            ),
          ),
        ),
      ],
    ),
  );
}
