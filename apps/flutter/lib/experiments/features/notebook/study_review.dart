import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/editor/paper.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'review_details.dart';
import 'study_deck.dart';

class ComposeCard extends StatefulWidget {
  const ComposeCard(this.data, this.onReview, this.close, {super.key});
  final Session data;
  final VoidCallback onReview, close;
  @override
  State<ComposeCard> createState() => _ComposeCard();
}

class _ComposeCard extends State<ComposeCard> {
  late final page = widget.data.selected;
  late final q = TextEditingController(
    text: page == widget.data.original
        ? 'What did Jory choose to do?'
        : 'What do you remember about ${page.name}?',
  );
  late final a = TextEditingController(
    text: page == widget.data.original
        ? 'He stayed past his watch without being asked.'
        : page.body.text.split('\n').first,
  );
  String? warning;
  @override
  void dispose() {
    a.dispose();
    q.dispose();
    super.dispose();
  }

  void save(bool review) {
    if (q.text.trim().isEmpty || a.text.trim().isEmpty) {
      setState(() => warning = 'Add a question and answer.');
      return;
    }
    final deck = widget.data.deck;
    final card = deck.save(page, q.text, a.text);
    unawaited(
      page.manuscript.insert([
        Piece(
          BlockKind.prompt,
          content: card.question,
          meta: {'answer': card.answer},
        ),
        Piece(BlockKind.paragraph),
      ]),
    );
    if (review) {
      deck.begin(card);
      widget.onReview();
    } else {
      widget.close();
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      text(books[page.book].title, 15, color: gold),
      gap(14),
      for (final (name, field) in [('Question', q), ('Answer', a)]) ...[
        TextField(
          controller: field,
          minLines: 2,
          maxLines: 6,
          decoration: InputDecoration(labelText: name, filled: true),
        ),
        gap(12),
      ],
      if (warning != null) text(warning!, 14, color: gold),
      Wrap(
        spacing: 7,
        runSpacing: 6,
        children: [
          action('Review now', null, () => save(true), primary: true),
          action('Save', Icons.bookmark_outline, () => save(false), flat: true),
        ],
      ),
      if (page.source.isNotEmpty) ...[
        gap(18),
        text('Chapter ${page.chapter}', 15, color: gold),
        gap(7),
        text(page.source, 19, book: true),
      ],
      action('Blank card', Icons.add, () {
        q.clear();
        a.clear();
      }, flat: true),
    ],
  );
}

class StudyReview extends StatefulWidget {
  const StudyReview(
    this.d,
    this.deck,
    this.close,
    this.toNote,
    this.explain, {
    super.key,
  });
  final Display d;
  final StudyDeck deck;
  final VoidCallback close, explain;
  final ValueChanged<Note> toNote;
  @override
  State<StudyReview> createState() => _ReviewState();
}

class _ReviewState extends State<StudyReview> {
  bool hint = false;
  late StudyCard? last = widget.deck.current;
  @override
  Widget build(BuildContext context) {
    final deck = widget.deck, d = widget.d;
    final card = deck.current ?? last;
    final stage = deck.step;
    final tv = d.couch;
    final main = tv
            ? 54.0
            : d.wide
            ? 39.0
            : 29.0,
        body = tv ? 34.0 : 21.0;
    void go(ReviewStep step) => setState(() => deck.step = step);
    void rate(bool value) => setState(() {
      last = card;
      deck.rate(value);
    });
    final history = stage == ReviewStep.history || card == null;
    if (card != null &&
        (stage == ReviewStep.explain || stage == ReviewStep.source)) {
      return ReviewDetails(d, card, stage, widget.close, go, widget.explain);
    }
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: text(
                d.mobile ? 'Review' : 'Notebook   /   Review',
                tv ? 26 : 16,
                color: muted,
                lines: 1,
              ),
            ),
            if (!history) text('1 of 1', tv ? 25 : 15, color: gold),
            if (!history && !tv && deck.history.isNotEmpty)
              action(
                'History',
                Icons.history,
                () => go(ReviewStep.history),
                flat: true,
                tv: tv,
              ),
            circle(
              'Close review',
              Icons.close,
              widget.close,
              flat: true,
              size: tv ? 64 : 44,
            ),
          ],
        ),
        Expanded(
          child: Center(
            child: SingleChildScrollView(
              padding: EdgeInsets.symmetric(
                horizontal: d.mobile ? 12 : 48,
                vertical: 18,
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: tv ? 1080 : 700),
                child: Column(
                  children: [
                    if (history) ...[
                      text('Review history', main, book: true),
                      if (deck.history.isEmpty)
                        text('No reviews this session', body, color: muted),
                      for (final record in deck.history) ...[
                        gap(14),
                        text(record.question, body),
                        text(
                          record.remembered ? 'Got it' : 'Review again',
                          body,
                          color: gold,
                        ),
                      ],
                      if (card != null && !tv)
                        action(
                          'Return to note',
                          Icons.note_alt_outlined,
                          () => widget.toNote(card.page),
                          tv: tv,
                        ),
                      if (deck.current != null)
                        action(
                          'Back to card',
                          Icons.arrow_back,
                          () => go(ReviewStep.answer),
                          tv: tv,
                        ),
                      if (deck.due.isNotEmpty)
                        action(
                          'Next card',
                          Icons.chevron_right,
                          () => setState(() {
                            hint = false;
                            deck.begin();
                            last = deck.current;
                          }),
                          primary: true,
                          tv: tv,
                          first: true,
                        ),
                    ] else ...[
                      if (!d.short)
                        Jacket(
                          card.page.book,
                          tv
                              ? 180
                              : d.h >= 700
                              ? 112
                              : 66,
                        ),
                      gap(16),
                      text(
                        '${books[card.page.book].title}   ·   Ch. ${card.page.chapter}',
                        tv ? 26 : 16,
                        color: gold,
                      ),
                      gap(14),
                      text(
                        card.question,
                        main,
                        book: true,
                        align: TextAlign.center,
                      ),
                      if (stage == ReviewStep.recall && hint) ...[
                        gap(16),
                        text(
                          card.page.source == quote
                              ? 'What had already ended before this scene?'
                              : card.page.source.isEmpty
                              ? 'Recall the moment you stopped to write this note.'
                              : 'Picture the scene. What changed from the beginning to the end?',
                          tv ? 31 : 19,
                          color: muted,
                          align: TextAlign.center,
                        ),
                      ],
                      if (stage != ReviewStep.recall) ...[
                        gap(18),
                        if (tv && card.page.source == quote) ...[
                          text('One interpretation', 25, color: gold),
                          gap(16),
                        ],
                        text(
                          card.answer,
                          body,
                          height: 1.42,
                          color: muted,
                          align: TextAlign.center,
                        ),
                        gap(20),
                        Wrap(
                          alignment: WrapAlignment.center,
                          spacing: 10,
                          runSpacing: 10,
                          children: [
                            if (card.page.source.isNotEmpty)
                              action(
                                'Source',
                                Icons.menu_book,
                                () => go(ReviewStep.source),
                                tv: tv,
                              ),
                            action(
                              'Explain',
                              Icons.chat_bubble_outline,
                              () => go(ReviewStep.explain),
                              tv: tv,
                            ),
                          ],
                        ),
                      ],
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
        if (!history)
          Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Wrap(
              spacing: 14,
              children: [
                if (stage == ReviewStep.recall) ...[
                  action(
                    hint ? 'Hide hint' : 'Hint',
                    Icons.lightbulb_outline,
                    () => setState(() => hint = !hint),
                    tv: tv,
                  ),
                  action(
                    'Show answer',
                    null,
                    () => go(ReviewStep.answer),
                    tv: tv,
                    primary: true,
                    first: true,
                  ),
                ] else ...[
                  action('Again', Icons.replay, () => rate(false), tv: tv),
                  action(
                    'Got it',
                    Icons.check,
                    () => rate(true),
                    primary: true,
                    first: true,
                    tv: tv,
                  ),
                ],
              ],
            ),
          ),
      ],
    );
  }
}
