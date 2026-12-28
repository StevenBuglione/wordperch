import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/unsent_words.dart';
import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../../kit.dart';
import '../../i18n/language.dart';
import '../../keeps_draft.dart';
import 'sheet.dart';

List<String> _wordsOf(PageBlock block) {
  final words = pictureWords(block);
  if (words.isNotEmpty) return [for (final word in words) word.text];
  final cells = block.kind == LineKind.table
      ? tableCells(block)
      : const <List<String>>[];
  if (cells.isNotEmpty) return [for (final row in cells) ...row];
  return [block.text];
}

typedef _Written = ({List<String> from, List<TextEditingController> fields});

Future<T?> _write<T>(
  BuildContext context,
  UnsentWords? unsent,
  String id,
  List<String> from,
  Widget Function(_Written written) sheet,
) async {
  final left = await unsent?.find(id, from: from);
  if (!context.mounted) return null;
  final fields = [
    for (final words in left ?? from) TextEditingController(text: words),
  ];
  void keep() => unawaited(
    unsent?.keep(id, from: from, now: [for (final it in fields) it.text]),
  );
  for (final field in fields) {
    field.addListener(keep);
  }
  final done = await showNotesSheet<T>(
    context,
    (_) => sheet((from: from, fields: fields)),
  );
  for (final field in fields) {
    field.removeListener(keep);
  }
  unawaited(unsent?.drop(id));
  return done;
}

Future<PageBlock?> changeWords(
  BuildContext context,
  PageBlock block, {
  UnsentWords? unsent,
}) => _write(
  context,
  unsent,
  'line/${block.id}',
  _wordsOf(block),
  (written) => _WordsSheet(block, written),
);

Future<String?> writeAnswer(
  BuildContext context,
  PageBlock block, {
  UnsentWords? unsent,
}) => _write(context, unsent, 'answer/${block.id}', [
  block.answer,
], (written) => _AnswerSheet(block, written));

class _WordsSheet extends StatefulWidget {
  const _WordsSheet(this.block, this.written);
  final PageBlock block;
  final _Written written;

  @override
  State<_WordsSheet> createState() => _WordsSheetState();
}

class _WordsSheetState extends State<_WordsSheet> {
  late final words = pictureWords(widget.block);
  late final cells = widget.block.kind == LineKind.table
      ? tableCells(widget.block)
      : const <List<String>>[];
  List<TextEditingController> get fields => widget.written.fields;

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
    before: widget.written.from,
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
  const _AnswerSheet(this.block, this.written);
  final PageBlock block;
  final _Written written;

  @override
  State<_AnswerSheet> createState() => _AnswerSheetState();
}

class _AnswerSheetState extends State<_AnswerSheet> {
  TextEditingController get field => widget.written.fields.single;

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => KeepsDraft(
    [field],
    before: widget.written.from,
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
