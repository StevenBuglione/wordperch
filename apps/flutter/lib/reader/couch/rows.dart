import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_glyph.dart';

abstract final class CouchText {
  static const page = 57.0;
  static const head = 40.0;
  static const quote = 36.0;
  static const name = 31.0;
  static const body = 29.0;
  static const small = 24.0;
}

Widget couchTitle(String words) => Semantics(
  header: true,
  child: text(words, CouchText.page, bold: true, tracking: -1.2, lines: 1),
);

Widget couchLabel(String words) => Padding(
  padding: const EdgeInsets.fromLTRB(CouchRow.inset, 26, CouchRow.inset, 10),
  child: Semantics(
    header: true,
    child: text(
      words,
      CouchText.small,
      weight: FontWeight.w600,
      color: muted,
      lines: 1,
    ),
  ),
);

class CouchRow extends StatelessWidget {
  const CouchRow(
    this.title,
    this.run, {
    this.detail,
    this.icon,
    this.picture,
    this.value,
    this.trailing,
    this.filled = false,
    this.chosen = false,
    this.here = false,
    this.first = false,
    this.lines = 2,
    this.detailLines = 1,
    this.serif = false,
    this.focusNode,
    this.focusChanged,
    this.hold,
    super.key,
  });
  final String title;
  final String? detail, value;
  final IconData? icon, trailing;
  final Widget? picture;
  final VoidCallback run;
  final VoidCallback? hold;
  final bool chosen, filled, here, first, serif;
  final int lines, detailLines;
  final FocusNode? focusNode;
  final ValueChanged<bool>? focusChanged;

  static const inset = 26.0;

  double get _corner => filled ? UiCorner.floating : UiCorner.group;

  @override
  Widget build(BuildContext context) => Press(
    [title, ?value, ?detail].join(', '),
    run,
    Builder(
      builder: (context) {
        final tone = Tones.of(context);
        return Semantics(
          selected: chosen || here,
          child: Container(
            decoration: (here || filled) && !Standing.of(context)
                ? BoxDecoration(
                    color: tone.ink.withValues(alpha: here ? .1 : .08),
                    borderRadius: BorderRadius.circular(_corner),
                  )
                : null,
            padding: const EdgeInsets.symmetric(
              horizontal: inset,
              vertical: 18,
            ),
            child: Row(
              spacing: 20,
              children: [
                ?picture,
                if (icon case final glyph?)
                  WpGlyph(glyph, size: 32, color: tone.ink),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 5,
                    children: [
                      text(
                        title,
                        CouchText.body,
                        weight: serif ? null : FontWeight.w600,
                        book: serif,
                        lines: lines,
                        height: serif ? 1.36 : 1.22,
                      ),
                      if (detail case final line?)
                        text(
                          line,
                          CouchText.small,
                          color: muted,
                          lines: detailLines,
                        ),
                    ],
                  ),
                ),
                if (value case final now?)
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 420),
                    child: text(
                      now,
                      CouchText.body,
                      color: muted,
                      lines: 2,
                      align: TextAlign.end,
                    ),
                  ),
                if (chosen)
                  WpGlyph(Icons.check, size: 30, color: tone.ink)
                else if (trailing case final glyph?)
                  WpGlyph(glyph, size: 28, color: tone.secondary),
              ],
            ),
          ),
        );
      },
    ),
    first: first,
    focusNode: focusNode,
    focusChanged: focusChanged,
    onLongPress: hold,
    radius: _corner,
    grow: false,
  );
}

class CouchNote extends StatelessWidget {
  const CouchNote(
    this.title,
    this.line, {
    this.icon,
    this.alone = false,
    super.key,
  });
  final bool alone;
  final String title;
  final String? line;
  final IconData? icon;

  @override
  Widget build(BuildContext context) =>
      alone ? Focus(debugLabel: 'Only words', child: _words()) : _words();

  Widget _words() => Center(
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 860),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        spacing: 18,
        children: [
          if (icon case final glyph?) WpGlyph(glyph, size: 72, color: muted),
          text(title, CouchText.head, bold: true, align: TextAlign.center),
          if (line case final words?)
            text(
              words,
              CouchText.body,
              color: muted,
              align: TextAlign.center,
              height: 1.4,
            ),
        ],
      ),
    ),
  );
}
