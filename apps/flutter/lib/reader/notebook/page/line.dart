import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/editing.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../../kit.dart';
import '../../../ui/notebook/pen.dart';
import '../../../ui/wp_glyph.dart';
import '../../chapter_name.dart' show chapterSpoken;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../page_cover.dart';
import 'found.dart';
import 'look.dart';
import 'picture.dart';
import 'reach.dart';

class PageLine extends StatelessWidget {
  const PageLine({
    required this.session,
    required this.page,
    required this.index,
    required this.look,
    required this.link,
    required this.check,
    required this.answer,
    this.pen,
    this.landing,
    this.tap,
    this.visit,
    super.key,
  });
  final LibrarySession session;
  final NotePage page;
  final int index;
  final PageLook look;
  final Widget? pen, landing;
  final Color link;
  final void Function(int offset, String? href)? tap;
  final VoidCallback check, answer;
  final VoidCallback? visit;

  PageBlock get block => page.blocks[index];

  @override
  Widget build(BuildContext context) {
    final kind = block.kind;
    final body = switch (kind) {
      LineKind.divider => _divider(),
      LineKind.picture => _picture(context),
      LineKind.table => _tapped(_table(context)),
      LineKind.link || LineKind.character => _tapped(_page(context)),
      LineKind.list || LineKind.ordered || LineKind.checklist => _item(context),
      LineKind.passage => _passage(context),
      LineKind.prompt => _prompt(context),
      LineKind.callout => _callout(),
      _ => _words(),
    };
    return block.depth == 0
        ? body
        : Padding(
            padding: EdgeInsetsDirectional.only(start: 20.0 * block.depth),
            child: body,
          );
  }

  Widget _words() =>
      pen ??
      landing ??
      StillWords(
        block.text,
        block.marks,
        look.pen(block.kind),
        link: link,
        tap: tap,
      );

  Widget _tapped(Widget child) => tap == null
      ? child
      : GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => tap!(0, null),
          child: child,
        );

  Widget _divider() => _tapped(
    SizedBox(
      height: 30,
      child: Center(
        child: SizedBox(
          width: double.infinity,
          height: 1,
          child: ColoredBox(color: look.tone.ink.withValues(alpha: .2)),
        ),
      ),
    ),
  );

  Widget _item(BuildContext context) {
    final style = look.style(block.kind);
    final line =
        MediaQuery.textScalerOf(context).scale(style.fontSize!) * style.height!;
    final checked = block.checked;
    return Stack(
      children: [
        Padding(
          padding: EdgeInsetsDirectional.only(
            start: block.kind == LineKind.list ? 20 : 34,
          ),
          child: Opacity(
            opacity: block.kind == LineKind.checklist && checked ? .6 : 1,
            child: _words(),
          ),
        ),
        PositionedDirectional(
          start: 0,
          top: 0,
          height: line,
          child: switch (block.kind) {
            LineKind.ordered => Align(
              alignment: AlignmentDirectional.centerStart,
              child: Text(
                '${numberOf(page, index)}.',
                style: style.copyWith(
                  color: look.accent,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
            ),
            LineKind.checklist => Transform.translate(
              offset: const Offset(-9, 0),
              child: OverflowBox(
                maxHeight: 44,
                maxWidth: 44,
                minHeight: 44,
                minWidth: 44,
                alignment: Alignment.centerLeft,
                child: LineReach(
                  write: check,
                  child: Semantics(
                    checked: checked,
                    label: block.text,
                    onTap: check,
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: check,
                      child: Center(
                        child: AnimatedContainer(
                          duration: motion(context, 180),
                          width: 24,
                          height: 24,
                          decoration: BoxDecoration(
                            shape: BoxShape.circle,
                            color: checked ? look.accent : null,
                            border: Border.all(
                              color: checked
                                  ? look.accent
                                  : look.tone.ink.withValues(alpha: .5),
                              width: 2,
                            ),
                          ),
                          child: checked
                              ? WpGlyph(
                                  Icons.check,
                                  size: 15,
                                  color: look.tone.navigationCanvas,
                                )
                              : null,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ).sized(26),
            _ => Center(
              child: Container(
                width: 7,
                height: 7,
                margin: const EdgeInsetsDirectional.only(start: 3),
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: look.accent,
                ),
              ),
            ),
          },
        ),
      ],
    );
  }

  Widget _callout() => DecoratedBox(
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(18),
      color: look.tone.ink.withValues(alpha: look.paper ? .06 : .09),
    ),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(16, 13, 12, 14),
      child: _words(),
    ),
  );

  Widget _picture(BuildContext context) {
    final from = pictureSource(context, block);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _tapped(PagePicture(block, look)),
        if (from.isNotEmpty)
          visit == null
              ? Padding(
                  padding: const EdgeInsets.symmetric(vertical: 9),
                  child: Text(
                    from,
                    style: type(15, color: look.tone.secondary, height: 1.3),
                  ),
                )
              : _from(context, from, block.spot?.book ?? page.card.book),
      ],
    );
  }

  Widget _from(BuildContext context, String from, String? book) => Press(
    from == context.words.pagesOpenPassage
        ? from
        : '$from. ${context.words.pagesOpenPassage}',
    visit ?? () {},
    Padding(
      padding: const EdgeInsets.only(top: 9),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (book != null) ...[
              PageCover(
                session,
                book,
                '',
                28,
                radius: 4,
                fallback: ColoredBox(color: look.second.withValues(alpha: .4)),
              ),
              gap(10),
            ],
            Flexible(
              child: Text(
                from,
                style: type(15, weight: FontWeight.w500, color: look.accent),
              ),
            ),
          ],
        ),
      ),
    ),
    grow: false,
    radius: 8,
  );

  Widget _passage(BuildContext context) {
    final place = chapterSpoken(
      context.words,
      block.chapter,
      page.chapterTitles[block.id],
    );
    final book = block.spot?.book ?? page.card.book;
    final visit = this.visit;
    final from =
        place ?? (visit == null ? null : context.words.pagesOpenPassage);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [_words(), if (from != null) _from(context, from, book)],
    );
  }

  Widget _prompt(BuildContext context) {
    final given = block.answer.trim();
    final flat = look.tone == Tones.contrast || AccessScope.opaque(context);
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(24),
        color: flat ? look.tone.raised : null,
        gradient: flat
            ? null
            : LinearGradient(
                begin: const Alignment(-1, -.7),
                end: const Alignment(1, .7),
                colors: [
                  look.second.withValues(alpha: look.paper ? .2 : .3),
                  look.glow.withValues(alpha: look.paper ? .18 : .26),
                ],
              ),
        border: Border.all(
          color: look.tone.ink.withValues(alpha: look.paper ? .1 : .12),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 16, 30, 6),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _words(),
            if (given.isNotEmpty) ...[
              gap(8),
              Text(given, style: type(17, height: 1.42, color: look.tone.ink)),
            ],
            if (given.isEmpty && block.text.trim().isEmpty)
              gap(10)
            else
              Press(
                given.isEmpty
                    ? context.words.pagesAnswer
                    : context.words.pagesChangeAnswer,
                answer,
                ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 44),
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    widthFactor: 1,
                    child: Text(
                      given.isEmpty
                          ? context.words.pagesAnswer
                          : context.words.pagesChangeAnswer,
                      style: type(
                        15,
                        weight: FontWeight.w600,
                        color: look.accent,
                      ),
                    ),
                  ),
                ),
                grow: false,
                radius: 8,
              ),
          ],
        ),
      ),
    );
  }

  Widget _page(BuildContext context) {
    final person = block.kind == LineKind.character;
    final title = page.titleOf(block).trim();
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44),
      child: Row(
        children: [
          SizedBox(
            width: 34,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: WpGlyph(
                person ? Icons.person_outline : Icons.link,
                size: 21,
                color: look.accent,
              ),
            ),
          ),
          Expanded(
            child: Text(
              title.isEmpty ? context.words.pagesUntitled : title,
              style: look
                  .style(LineKind.paragraph)
                  .copyWith(
                    decoration: TextDecoration.underline,
                    decorationColor: look.accent.withValues(alpha: .6),
                    decorationThickness: 1.4,
                  ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _table(BuildContext context) {
    final rows = tableCells(block);
    if (rows.isEmpty) return _words();
    final wide = rows.map((row) => row.length).reduce((a, b) => a > b ? a : b);
    final line = BorderSide(color: look.tone.ink.withValues(alpha: .16));
    Widget table({double? column}) => Table(
      border: TableBorder(horizontalInside: line),
      defaultColumnWidth: column == null
          ? const FlexColumnWidth()
          : FixedColumnWidth(column),
      children: [
        for (final (i, row) in rows.indexed)
          TableRow(
            children: [
              for (var c = 0; c < wide; c++)
                Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(0, 10, 12, 10),
                  child: Text(
                    c < row.length ? row[c] : '',
                    style: type(
                      15,
                      height: 1.36,
                      color: i == 0 ? look.accent : look.tone.ink,
                      weight: i == 0 ? FontWeight.w600 : null,
                    ),
                  ),
                ),
            ],
          ),
      ],
    );
    final roomy = wide <= 3 && MediaQuery.textScalerOf(context).scale(16) <= 22;
    if (roomy) return table();
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: table(column: MediaQuery.textScalerOf(context).scale(132)),
    );
  }
}

extension on Widget {
  Widget sized(double width) => SizedBox(width: width, child: this);
}
