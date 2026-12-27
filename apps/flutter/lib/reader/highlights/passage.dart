import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/book_outline.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/hold_menu.dart';
import '../../ui/worded_end.dart';
import '../chapter_name.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../notes/hold.dart';

final _tag = RegExp(
  r'(^|[^\p{L}\p{N}_&])#[\p{L}\p{N}][\p{L}\p{N}_-]{0,39}',
  unicode: true,
);
String withoutTags(String body) => body
    .split('\n')
    .map(
      (line) => line
          .replaceAllMapped(_tag, (m) => m[1]!)
          .replaceAll(RegExp(r'[ \t]{2,}'), ' ')
          .trim(),
    )
    .join('\n')
    .replaceAll(RegExp(r'\n{3,}'), '\n\n')
    .trim();

class Passage extends StatefulWidget {
  const Passage(
    this.row,
    this.pickTag,
    this.open, {
    this.autofocus = false,
    super.key,
  });
  final Json row;
  final ValueChanged<String> pickTag;
  final VoidCallback? open;
  final bool autofocus;
  @override
  State<Passage> createState() => _Passage();
}

class _Passage extends State<Passage> {
  bool focused = false;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    final row = widget.row;
    final date = MaterialLocalizations.of(context).formatMediumDate(
      DateTime.fromMillisecondsSinceEpoch((row['createdAt'] as int) * 1000),
    );
    final note = notePiece(row['note'] as String? ?? '');
    final body = tv ? note : withoutTags(note);
    final tags = (row['tags'] as List? ?? []).cast<String>();
    final ink = focused ? Colors.black : white;
    final soft = focused ? Colors.black87 : muted;
    final face = Padding(
      padding: EdgeInsets.all(tv ? 20 : 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            [
              row['bookTitle'],
              ?namedChapter(
                context.words,
                saidNumber(
                  row['chapter'] as int?,
                  row['chapterTitle'] as String?,
                ),
                row['chapterTitle'] as String?,
              ),
              date,
            ].join('  ·  '),
            tv ? 22 : 14,
            lines: stacksRows(context) ? 3 : 1,
            color: soft,
            phone: PhoneText.note,
          ),
          gap(8),
          Container(
            decoration: BoxDecoration(
              border: Border(left: BorderSide(width: 3, color: soft)),
            ),
            padding: const EdgeInsets.only(left: 14),
            child: text(
              (row['quote'] as String).trim(),
              tv ? 28 : 18,
              book: true,
              lines: 5,
              height: 1.32,
              color: ink,
              phone: PhoneText.body,
            ),
          ),
          if (body.isNotEmpty) ...[
            gap(7),
            text(body, tv ? 23 : 15, lines: 4, height: 1.4, color: soft),
          ],
          if (widget.open == null) ...[
            gap(7),
            text(
              context.words.notesHighlightsWaiting,
              tv ? 21 : 14,
              color: soft,
              phone: PhoneText.second,
            ),
          ],
        ],
      ),
    );
    final quote = (row['quote'] as String).trim();
    VoidCallback? hold(BuildContext words) => displayOf(context).mobile
        ? () => unawaited(
            holdPassage(words, quote, open: widget.open, lifted: face),
          )
        : null;
    return Material(
      color: focused ? Colors.white : Colors.transparent,
      borderRadius: BorderRadius.circular(tv ? 24 : 18),
      clipBehavior: Clip.antiAlias,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Builder(
            builder: (words) => Semantics(
              button: widget.open != null,
              container: true,
              onLongPress: hold(words),
              child: HoldMenu(
                open: hold(words),
                child: InkWell(
                  onTap: widget.open,
                  autofocus: widget.autofocus,
                  onFocusChange: (v) => setState(() => focused = v),
                  child: face,
                ),
              ),
            ),
          ),
          if (!tv && tags.isNotEmpty)
            Wrap(
              spacing: 6,
              children: [
                for (final tag in tags)
                  TextButton(
                    style: TextButton.styleFrom(
                      minimumSize: const Size(44, 44),
                      visualDensity: VisualDensity.standard,
                      foregroundColor: Tones.of(context).accent,
                    ),
                    onPressed: () => widget.pickTag(tag),
                    child: Text('#$tag'),
                  ),
              ],
            ),
        ],
      ),
    );
  }
}
