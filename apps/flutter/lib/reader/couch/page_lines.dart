import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/block.dart';
import '../../domain/notebook/editing.dart' show numberOf;
import '../../domain/notebook/note_page.dart';
import '../../domain/notebook/picture_words.dart' show pictureOf;
import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_glyph.dart';
import '../answers/card.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';
import '../notebook/search.dart' show pageIcon;
import 'panes.dart';
import 'picture.dart';
import 'rows.dart';

class CouchPassage extends StatelessWidget {
  const CouchPassage(this.quote, this.where, this.run, {super.key});
  final String quote;
  final String? where;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final words = Padding(
      padding: const EdgeInsets.symmetric(
        horizontal: ReadStep.inset,
        vertical: 22,
      ),
      child: Row(
        spacing: 24,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 10,
              children: [
                text(
                  context.words.quotedOnce(quote),
                  34,
                  book: true,
                  height: 1.38,
                ),
                if (where case final line?)
                  text(line, CouchText.small, color: muted, lines: 1),
              ],
            ),
          ),
          if (run != null)
            Builder(
              builder: (context) => WpGlyph(
                Icons.chevron_right,
                size: 28,
                color: Tones.of(context).secondary,
              ),
            ),
        ],
      ),
    );
    final open = run;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: open == null
          ? words
          : Press(
              [quote, ?where, context.words.couchOpenInBook].join('. '),
              open,
              Builder(
                builder: (context) => DecoratedBox(
                  decoration: BoxDecoration(
                    color: Standing.of(context)
                        ? null
                        : Tones.of(context).ink.withValues(alpha: .07),
                    borderRadius: BorderRadius.circular(UiCorner.group),
                  ),
                  child: words,
                ),
              ),
              radius: UiCorner.group,
              grow: false,
            ),
    );
  }
}

class CouchLine extends StatelessWidget {
  const CouchLine(
    this.page,
    this.index, {
    required this.passage,
    required this.open,
    super.key,
  });
  final NotePage page;
  final int index;
  final void Function(PageBlock block) passage;
  final void Function(String page) open;

  PageBlock get block => page.blocks[index];

  static bool shows(PageBlock block) =>
      block.kind == LineKind.divider ||
      block.kind == LineKind.picture ||
      block.kind == LineKind.table ||
      block.text.trim().isNotEmpty ||
      block.answer.trim().isNotEmpty;

  @override
  Widget build(BuildContext context) {
    final cue = switch (block.fields['cue']) {
      final String cue when cue.trim().isNotEmpty => cue.trim(),
      _ => null,
    };
    final line = _line(context);
    if (cue == null || block.kind == LineKind.prompt) return line;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _inset(
          text(cue, CouchText.body, weight: FontWeight.w600, color: muted),
          top: 18,
        ),
        line,
      ],
    );
  }

  Widget _inset(Widget child, {double top = 11, double bottom = 11}) => Padding(
    padding: EdgeInsets.fromLTRB(ReadStep.inset, top, ReadStep.inset, bottom),
    child: child,
  );

  Widget _said(BuildContext context, {double size = CouchText.name}) =>
      Text.rich(
        markedWords(
          block,
          type(
            size,
            height: 1.48,
            weight: MediaQuery.boldTextOf(context) ? FontWeight.w600 : null,
            color: Tones.of(context).ink,
          ),
        ),
      );

  Widget _line(BuildContext context) {
    final words = context.words;
    switch (block.kind) {
      case LineKind.heading:
        return _inset(
          Semantics(
            header: true,
            child: text(
              block.text,
              CouchText.head,
              bold: true,
              tracking: -.6,
              height: 1.2,
            ),
          ),
          top: 40,
          bottom: 8,
        );
      case LineKind.list || LineKind.ordered || LineKind.checklist:
        return _item(context);
      case LineKind.callout:
        return _inset(
          DecoratedBox(
            decoration: BoxDecoration(
              color: Tones.of(context).ink.withValues(alpha: .07),
              borderRadius: BorderRadius.circular(UiCorner.group),
            ),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 30, vertical: 24),
              child: _said(context),
            ),
          ),
        );
      case LineKind.divider:
        return const SizedBox(height: 56);
      case LineKind.passage:
        return CouchPassage(
          block.text.trim(),
          chapterSpoken(words, block.chapter, page.chapterTitles[block.id]),
          block.exact ? () => passage(block) : null,
        );
      case LineKind.link || LineKind.character:
        final to = block.linked;
        final known = page.links.any((link) => link.page == to);
        if (to == null || !known) return _inset(_said(context));
        return CouchRow(
          page.titleOf(block),
          () => open(to),
          icon: pageIcon(page.links.firstWhere((link) => link.page == to).kind),
          trailing: Icons.chevron_right,
        );
      case LineKind.prompt:
        return _inset(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 10,
            children: [
              text(
                block.text.trim(),
                CouchText.name,
                weight: FontWeight.w700,
                height: 1.36,
              ),
              block.answer.trim().isEmpty
                  ? text(words.pagesWondering, CouchText.body, color: muted)
                  : text(block.answer.trim(), CouchText.name, height: 1.48),
            ],
          ),
          top: 20,
          bottom: 20,
        );
      case LineKind.table:
        return _inset(_table(context), top: 20, bottom: 20);
      case LineKind.picture:
        final picture = pictureOf(block);
        if (picture == null) return _inset(_said(context));
        return _inset(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Press(
              '${picture['title'] ?? block.text}',
              () =>
                  showCouchPicture(context, {...picture, 'plain': block.text}),
              CouchPicture(
                width: 720,
                child: PictureCard(picture, null, ask: (_) {}),
              ),
              radius: 48,
              look: FocusLook.lift,
            ),
          ),
          top: 20,
          bottom: 20,
        );
      case LineKind.paragraph || LineKind.research || null:
        return _inset(_said(context));
    }
  }

  Widget _item(BuildContext context) {
    final ink = Tones.of(context).ink;
    final sign = switch (block.kind) {
      LineKind.ordered => text('${numberOf(page, index)}.', CouchText.name),
      LineKind.checklist => WpGlyph(
        block.checked ? Icons.check_circle : Icons.radio_button_unchecked,
        size: 32,
        color: ink,
      ),
      _ => text('•', CouchText.name),
    };
    return Padding(
      padding: EdgeInsetsDirectional.only(start: 40.0 * block.depth),
      child: _inset(
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: EdgeInsets.only(
                top: block.kind == LineKind.checklist ? 8 : 3,
              ),
              child: SizedBox(width: 56, child: sign),
            ),
            Expanded(child: _said(context)),
          ],
        ),
        top: 7,
        bottom: 7,
      ),
    );
  }

  Widget _table(BuildContext context) {
    final rows = [
      if (block.fields['cells'] case final List<dynamic> rows)
        for (final row in rows)
          if (row is List) [for (final cell in row) '$cell'],
    ];
    if (rows.isEmpty) return _said(context);
    final wide = rows.fold(
      0,
      (most, row) => most > row.length ? most : row.length,
    );
    final edge = Tones.of(context).ink.withValues(alpha: .14);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 16,
      children: [
        Table(
          border: TableBorder(horizontalInside: BorderSide(color: edge)),
          children: [
            for (final (i, row) in rows.indexed)
              TableRow(
                children: [
                  for (var at = 0; at < wide; at++)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(
                        top: 16,
                        bottom: 16,
                        end: 24,
                      ),
                      child: text(
                        at < row.length ? row[at] : '',
                        CouchText.body,
                        weight: i == 0 ? FontWeight.w600 : null,
                        color: i == 0 ? muted : white,
                      ),
                    ),
                ],
              ),
          ],
        ),
      ],
    );
  }
}

TextSpan markedWords(PageBlock block, TextStyle style) {
  final words = block.text;
  final spans = <TextSpan>[];
  var from = 0;
  for (final mark in block.marks) {
    final end = mark.end.clamp(from, words.length);
    if (end == from) continue;
    spans.add(
      TextSpan(
        text: words.substring(from, end),
        style: TextStyle(
          fontWeight: mark.look['bold'] == true ? FontWeight.w700 : null,
          fontStyle: mark.look['italic'] == true ? FontStyle.italic : null,
          decoration: mark.look['strikethrough'] == true
              ? TextDecoration.lineThrough
              : null,
        ),
      ),
    );
    from = end;
  }
  if (from < words.length) spans.add(TextSpan(text: words.substring(from)));
  return TextSpan(style: style, children: spans);
}
