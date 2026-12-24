import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival.dart';
import 'arrival_card.dart';
import 'field.dart';

String noneOf(About about) => switch (about) {
  About.book => 'None of these',
  About.series => 'On its own',
  About.author => 'Someone else',
};

class QuestionBody extends StatefulWidget {
  const QuestionBody(
    this.arrival,
    this.question, {
    this.answer,
    this.inBook = false,
    super.key,
  });
  final Arrival arrival;
  final Question question;
  final ValueChanged<Choice?>? answer;
  final bool inBook;

  @override
  State<QuestionBody> createState() => _QuestionBodyState();
}

class _QuestionBodyState extends State<QuestionBody> {
  bool searching = false;

  void _answer(Choice? choice) => (widget.answer ?? (_) {})(choice);

  void _none() => widget.question.typed.isEmpty
      ? _answer(null)
      : setState(() => searching = true);

  @override
  Widget build(BuildContext context) {
    final question = widget.question;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _head(context),
        gap(20),
        if (searching)
          SearchAnswer(question, _answer)
        else
          ChoiceRow(question, _answer),
        gap(18),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            if (searching)
              Pill('Leave it as it is', () => _answer(null))
            else
              Pill(noneOf(question.about), _none),
            if (!widget.inBook) Pill('Read it now', () {}),
          ],
        ),
      ],
    );
  }

  (String, String) get _words => switch (widget.question) {
    final asked when !searching => (asked.ask, asked.clue),
    Question(about: About.author, :final typed) => (
      'Who is $typed?',
      'Look among your authors.',
    ),
    Question(:final ask) => (ask, 'Look by title, author or ISBN.'),
  };

  Widget _head(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 14,
    children: [
      if (!widget.inBook) ArrivingCover(widget.arrival, 78),
      Expanded(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              _words.$1,
              20,
              weight: FontWeight.w700,
              tracking: -.5,
              height: 1.16,
            ),
            gap(4),
            text(_words.$2, 15, color: quietOnTint(context), tracking: -.2),
          ],
        ),
      ),
    ],
  );
}

class SearchAnswer extends StatefulWidget {
  const SearchAnswer(this.question, this.answer, {super.key});
  final Question question;
  final ValueChanged<Choice?> answer;

  @override
  State<SearchAnswer> createState() => _SearchAnswerState();
}

class _SearchAnswerState extends State<SearchAnswer> {
  late final words = TextEditingController(text: widget.question.typed);

  @override
  void dispose() {
    words.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      Field(
        words,
        hint: switch (widget.question.about) {
          About.book => 'Title, author or ISBN',
          About.series => 'Name of the series',
          About.author => 'Name of the author',
        },
        icon: Icons.search,
      ),
      gap(6),
      for (final choice in widget.question.found)
        Press(
          '${choice.name}, ${choice.note}',
          () => widget.answer(choice),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Row(
              spacing: 14,
              children: [
                SeatedCover(choice.covers.first, 60),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        choice.name,
                        17,
                        book: widget.question.about != About.series,
                        tracking: -.2,
                      ),
                      gap(1),
                      text(choice.note, 13, color: quietOnTint(context)),
                    ],
                  ),
                ),
              ],
            ),
          ),
          radius: 10,
          grow: false,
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
