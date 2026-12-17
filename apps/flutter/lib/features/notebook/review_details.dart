import 'package:flutter/material.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'study_deck.dart';

/// Mirrors JournalRecall's secondary panel. Coaching and checking a source
/// never rate the card. The TV reads only its sample card and passage.
class ReviewDetails extends StatefulWidget {
  const ReviewDetails(
    this.d,
    this.card,
    this.step,
    this.close,
    this.go,
    this.discuss, {
    super.key,
  });
  final Display d;
  final StudyCard card;
  final ReviewStep step;
  final VoidCallback close, discuss;
  final ValueChanged<ReviewStep> go;

  @override
  State<ReviewDetails> createState() => _Details();
}

class _Details extends State<ReviewDetails> {
  bool follow = false;
  Display get d => widget.d;
  StudyCard get card => widget.card;
  bool get tv => d.couch;
  String get location =>
      '${books[card.page.book].title}   ·   Ch. ${card.page.chapter}';
  String get response {
    if (card.page.source == quote) {
      return follow
          ? 'Staying was his choice. Does that tell us why he stayed, or are we filling in the motive ourselves?'
          : 'His watch had ended. What does the phrase “no one had asked him to” add to your reading of that choice?';
    }
    if (card.page.source.isEmpty) {
      return follow
          ? 'What could you look for in the book to test your answer?'
          : 'Try saying your idea in one sentence. Can you think of an example that would change your mind?';
    }
    return follow
        ? 'Which words support your answer, and what part is your interpretation?'
        : 'Look back at the passage. Which detail would you use to explain your answer to someone else?';
  }

  Widget _passage() {
    final inset = tv
        ? 30.0
        : d.split
        ? 24.0
        : 16.0;
    final page = card.page;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Container(
        width: double.infinity,
        decoration: const BoxDecoration(
          border: Border(left: BorderSide(color: gold, width: 3)),
        ),
        padding: EdgeInsets.only(left: inset, right: 6),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              'Chapter ${page.chapter}   ·   ${books[page.book].title}',
              tv
                  ? 26
                  : d.split
                  ? 17
                  : 15,
              color: gold,
              weight: FontWeight.w500,
            ),
            Padding(
              padding: EdgeInsets.symmetric(vertical: inset * .27),
              child: text(
                page.source,
                (tv
                        ? 30
                        : d.split
                        ? 18
                        : 17) *
                    1.19,
                book: true,
                height: 1.4,
              ),
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final beside = d.w >= 960 || d.short;
    return Column(
      children: [
        SizedBox(
          height: tv
              ? 94
              : d.short
              ? 47
              : 66,
          child: Row(
            spacing: 9,
            children: [
              Expanded(
                child: text(
                  d.mobile ? 'Review' : 'Notebook   /   Review',
                  tv ? 29 : 17,
                  lines: 1,
                ),
              ),
              text('1 of 1', tv ? 25 : 15, color: gold),
              circle(
                'Close review',
                Icons.close,
                widget.close,
                flat: true,
                size: tv ? 68 : 44,
              ),
            ],
          ),
        ),
        Expanded(
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: tv ? 1620 : 1180),
            child: Row(
              spacing: d.short ? 12 : 32,
              children: [
                if (beside)
                  Expanded(
                    flex: 100,
                    child: SingleChildScrollView(
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      child: Column(
                        spacing: tv ? 26 : 16,
                        children: [
                          if (!d.short)
                            Jacket(
                              card.page.book,
                              tv
                                  ? 180
                                  : d.h >= 700
                                  ? 94
                                  : 66,
                            ),
                          text(
                            location,
                            tv ? 26 : 16,
                            color: gold,
                            align: TextAlign.center,
                          ),
                          text(
                            card.question,
                            tv
                                ? 54
                                : d.wide
                                ? 39
                                : 29,
                            book: true,
                            height: 1.24,
                            align: TextAlign.center,
                          ),
                          if (tv && card.page.source == quote)
                            text('One interpretation', 25, color: gold),
                          text(
                            card.answer,
                            tv ? 34 : 21,
                            color: muted,
                            height: 1.42,
                            align: TextAlign.center,
                          ),
                        ],
                      ),
                    ),
                  ),
                Expanded(
                  flex: 82,
                  child: SingleChildScrollView(
                    key: ValueKey(widget.step),
                    child: Container(
                      decoration: pane(
                        radius: 22,
                        fill: const Color(0x19ffffff),
                        line: glass,
                      ),
                      padding: EdgeInsets.all(tv ? 34 : 20),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: tv ? 21 : 13,
                        children: [
                          if (!beside)
                            text(
                              card.question,
                              20,
                              book: true,
                              lines: 3,
                              height: 1.3,
                            ),
                          if (widget.step == ReviewStep.explain) ...[
                            text(
                              'Ask   ·   This card',
                              tv ? 26 : 16,
                              color: gold,
                            ),
                            text(
                              follow
                                  ? 'What should I question?'
                                  : 'Help me think it through.',
                              tv ? 30 : 18,
                              color: muted,
                              weight: FontWeight.w500,
                            ),
                            text(
                              response,
                              tv ? 33 : 21,
                              book: true,
                              height: 1.36,
                            ),
                            if (!follow)
                              action(
                                'Challenge me',
                                null,
                                () => setState(() => follow = true),
                                tv: tv,
                              )
                            else if (!tv)
                              action(
                                'Discuss in Ask',
                                Icons.forum_outlined,
                                widget.discuss,
                                flat: true,
                              ),
                            action(
                              card.page.source.isEmpty
                                  ? 'See note'
                                  : 'See source',
                              Icons.menu_book,
                              () => widget.go(ReviewStep.source),
                              tv: tv,
                            ),
                          ] else ...[
                            if (card.page.source.isNotEmpty) _passage(),
                            if (!tv && card.page.body.text.isNotEmpty) ...[
                              text('Your note', 16, color: gold),
                              text(card.page.body.text, 18, height: 1.38),
                            ],
                          ],
                          action(
                            'Back to card',
                            Icons.chevron_left,
                            () => widget.go(ReviewStep.answer),
                            tv: tv,
                            first: tv,
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        gap(
          d.short
              ? 8
              : tv
              ? 56
              : 32,
        ),
      ],
    );
  }
}
