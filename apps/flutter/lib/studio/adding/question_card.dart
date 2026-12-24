import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival.dart';
import 'arrival_card.dart';

String noneOf(About about) => switch (about) {
  About.book => 'None of these',
  About.series => 'On its own',
  About.author => 'Someone else',
};

class QuestionBody extends StatelessWidget {
  const QuestionBody(this.arrival, this.question, {this.answer, super.key});
  final Arrival arrival;
  final Question question;
  final ValueChanged<Choice?>? answer;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 14,
        children: [
          ArrivingCover(arrival, 78),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  question.ask,
                  20,
                  weight: FontWeight.w700,
                  tracking: -.5,
                  height: 1.16,
                ),
                gap(4),
                text(
                  question.clue,
                  15,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
              ],
            ),
          ),
        ],
      ),
      gap(20),
      ChoiceRow(question, answer ?? (_) {}),
      gap(18),
      Row(
        spacing: 8,
        children: [
          Pill(noneOf(question.about), () => (answer ?? (_) {})(null)),
          Pill('Read it now', () {}),
        ],
      ),
    ],
  );
}

class ChoiceRow extends StatelessWidget {
  const ChoiceRow(this.question, this.answer, {super.key});
  final Question question;
  final ValueChanged<Choice?> answer;

  @override
  Widget build(BuildContext context) {
    final all = question.choices;
    if (largeText(context)) {
      return Column(
        spacing: 14,
        children: [
          for (final choice in all)
            _Offer(choice, question.about, () => answer(choice), wide: true),
        ],
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 14,
      children: [
        for (final choice in all)
          Expanded(child: _Offer(choice, question.about, () => answer(choice))),
      ],
    );
  }
}

class _Offer extends StatelessWidget {
  const _Offer(this.choice, this.about, this.take, {this.wide = false});
  final Choice choice;
  final About about;
  final VoidCallback take;
  final bool wide;

  @override
  Widget build(BuildContext context) {
    final cover = choice.covers.length > 1
        ? CoverPile(choice.covers, 138, step: 11)
        : SeatedCover(choice.covers.single, 138, widest: 96);
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          choice.name,
          about == About.book ? 15 : 17,
          book: about != About.series,
          weight: about == About.series ? FontWeight.w600 : FontWeight.w500,
          tracking: -.2,
          height: 1.18,
          lines: 2,
        ),
        gap(2),
        text(choice.note, 13, color: quietOnTint(context), lines: 2),
        if (choice.guess) ...[
          gap(3),
          text('ChatGPT’s guess', 13, weight: FontWeight.w500, tracking: -.2),
        ],
      ],
    );
    return Press(
      '${choice.name}, ${choice.note}',
      take,
      wide
          ? Row(
              spacing: 16,
              children: [
                cover,
                Expanded(child: words),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SizedBox(
                  height: 138,
                  child: Align(
                    alignment: AlignmentDirectional.bottomStart,
                    child: cover,
                  ),
                ),
                gap(10),
                words,
              ],
            ),
      radius: 10,
      grow: false,
    );
  }
}
