import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'conversations.dart';

/// Reading an excerpt is temporary. It never starts playback, changes books
/// or writes the cited chapter into the reading list.
class Citation {
  const Citation(
    this.book,
    this.chapter,
    this.heading,
    this.before,
    this.mark,
    this.after,
  );
  final int book, chapter;
  final String heading, before, mark, after;
  static const gate = Citation(
    0,
    6,
    'The river gate',
    'The harbour was empty by the time Mara reached the stone steps. The bell had rung an hour ago.',
    quote,
    'She drew the key from her pocket and held it out to him.',
  );
  static const map = Citation(
    0,
    2,
    'Her mother’s lesson',
    'Her mother laid out the map on the kitchen table.',
    '“One hour for each line,” she said. “Count them and you’ll know when the gate will close.”',
    'Mara ran a finger over the ink.',
  );

  factory Citation.forTurn(Turn? turn, ReadingScope scope) {
    if (turn?.example == Example.compare ||
        turn?.example == Example.guide ||
        (turn?.example == Example.bond && turn?.event == 0)) {
      return map;
    }
    final ids = (turn?.scope ?? scope).matches;
    final id = ids.isEmpty
        ? 0
        : ids[(turn?.event ?? 0).clamp(0, ids.length - 1)];
    return id == 0
        ? gate
        : Citation(id, 1, books[id].title, '', books[id].line, '');
  }
}

class CitationText extends StatelessWidget {
  const CitationText(this.d, this.citation, {super.key});
  final Display d;
  final Citation citation;
  @override
  Widget build(BuildContext context) {
    final c = citation;
    final tv = d.couch;
    final prose = type(
      tv
          ? 48
          : d.split
          ? 24
          : 21,
      book: true,
      height: tv ? 1.26 : 1.45,
      color: tv ? muted : white,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (tv) ...[
          text(
            'Chapter ${c.chapter} · ${c == Citation.map ? "The map" : c.heading}',
            34,
            color: gold,
          ),
          gap(34),
        ] else ...[
          text('CHAPTER ${c.chapter}', 13, color: muted, tracking: 2.6),
          gap(12),
          text(c.heading, 34, book: true),
          gap(28),
        ],
        if (c.before.isNotEmpty) ...[
          Text(
            tv && c == Citation.gate
                ? 'The bell had rung an hour ago.'
                : c.before,
            style: prose,
          ),
          gap(tv ? 20 : 12),
        ],
        Text(
          c.mark,
          style: prose.copyWith(
            color: white,
            fontSize: tv ? 54 : prose.fontSize,
            height: tv ? 1.34 : prose.height,
            backgroundColor: gold.withValues(alpha: tv ? 0.20 : 0.21),
          ),
        ),
        gap(tv ? 20 : 12),
        if (c.after.isNotEmpty) ...[
          Text(c.after, style: prose),
          gap(tv ? 20 : 12),
        ],
      ],
    );
  }
}

class CitationReader extends StatelessWidget {
  const CitationReader(this.d, this.citation, this.notebook, {super.key});
  final Display d;
  final Citation citation;
  final VoidCallback notebook;

  @override
  Widget build(BuildContext context) {
    void close() => Navigator.pop(context);
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): close,
        const SingleActivator(LogicalKeyboardKey.goBack): close,
      },
      child: Scaffold(
        backgroundColor: base,
        body: Padding(
          padding: EdgeInsets.fromLTRB(
            d.side + 20,
            d.top,
            d.side + 20,
            d.bottom + 10,
          ),
          child: Column(
            children: [
              SizedBox(
                height: 60,
                child: Row(
                  children: [
                    circle('Return', Icons.chevron_left, close, flat: true),
                    Expanded(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          text(
                            books[citation.book].title,
                            17,
                            weight: FontWeight.w500,
                            lines: 1,
                          ),
                          text('Chapter ${citation.chapter}', 14, color: muted),
                        ],
                      ),
                    ),
                    circle('Notebook', Icons.edit_note, notebook, flat: true),
                  ],
                ),
              ),
              Expanded(
                child: Align(
                  alignment: Alignment.topCenter,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 620),
                    child: SingleChildScrollView(
                      padding: EdgeInsets.only(top: d.split ? 54 : 10),
                      child: CitationText(d, citation),
                    ),
                  ),
                ),
              ),
              action(
                'Return to chat',
                Icons.chat_bubble_outline,
                close,
                flat: true,
                first: true,
                tint: gold,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
