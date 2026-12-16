import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import '../../books.dart';
import 'study_deck.dart';
import 'paper.dart';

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
    page.manuscript.insert([
      Piece(
        BlockKind.prompt,
        content: card.question,
        meta: {'answer': card.answer},
      ),
      Piece(BlockKind.paragraph),
    ]);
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
  late StudyCard? last = widget.deck.current;
  @override
  Widget build(BuildContext context) {
    final deck = widget.deck, d = widget.d;
    final card = deck.current ?? last;
    final stage = deck.step;
    final tv = d.couch;
    final main = tv
            ? 49.0
            : d.mobile
            ? 29.0
            : 38.0,
        body = tv ? 29.0 : 19.0;
    void go(ReviewStep step) => setState(() => deck.step = step);
    void rate(bool value) => setState(() {
      last = card;
      deck.rate(value);
    });
    final history = stage == ReviewStep.history || card == null;
    return Column(
      children: [
        Row(
          children: [
            Expanded(
              child: text(
                'Notebook    /    Review',
                tv ? 26 : 16,
                color: muted,
                lines: 1,
              ),
            ),
            if (!history)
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
                            deck.begin();
                            last = deck.current;
                          }),
                          primary: true,
                          tv: tv,
                          first: true,
                        ),
                    ] else ...[
                      if (!d.short) Jacket(card.page.book, tv ? 140 : 92),
                      gap(16),
                      text(
                        '${books[card.page.book].title}   ·   Ch. ${card.page.chapter}',
                        body - 2,
                        color: gold,
                      ),
                      gap(14),
                      text(
                        card.question,
                        main,
                        book: true,
                        align: TextAlign.center,
                      ),
                      if (stage != ReviewStep.recall) ...[
                        gap(18),
                        text(card.answer, body, align: TextAlign.center),
                        if (stage == ReviewStep.source) ...[
                          gap(22),
                          text(
                            card.page.source,
                            body + 2,
                            book: true,
                            align: TextAlign.center,
                          ),
                        ] else if (stage == ReviewStep.explain) ...[
                          gap(22),
                          text(
                            card.question.startsWith('What did Jory')
                                ? 'Look at what happens after his watch ends. Could he have gone home?'
                                : 'Find one line that supports your answer. What changed?',
                            body,
                            color: muted,
                            align: TextAlign.center,
                          ),
                          if (!tv)
                            action(
                              'Discuss in Ask',
                              Icons.forum_outlined,
                              widget.explain,
                              flat: true,
                            ),
                        ],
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
                              Icons.tips_and_updates_outlined,
                              () => go(ReviewStep.explain),
                              tv: tv,
                            ),
                            if (stage != ReviewStep.answer)
                              action(
                                'Back to card',
                                Icons.undo,
                                () => go(ReviewStep.answer),
                                flat: true,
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
                if (stage == ReviewStep.recall)
                  action(
                    'Reveal answer',
                    Icons.visibility_outlined,
                    () => go(ReviewStep.answer),
                    tv: tv,
                    primary: true,
                    first: true,
                  )
                else ...[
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
