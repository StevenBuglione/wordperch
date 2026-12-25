import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/test_me/flight.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'plan.dart';
import 'run.dart';
import 'verdict.dart';
import 'words.dart';

class ReadingWords extends StatefulWidget {
  const ReadingWords(this.said, {super.key});
  final String said;

  @override
  State<ReadingWords> createState() => _ReadingWordsState();
}

class _ReadingWordsState extends State<ReadingWords>
    with SingleTickerProviderStateMixin {
  late final breath = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1300),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      breath.stop();
    } else if (!breath.isAnimating) {
      breath.repeat(reverse: true);
    }
  }

  @override
  void dispose() {
    breath.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final sizes = LineSizes.of(context), ink = Tones.of(context).ink;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        FadeTransition(
          opacity: Tween(begin: 1.0, end: .5).animate(breath),
          child: Text(
            widget.said,
            style: LineFlight.large(sizes.passage * 1.27, ink),
          ),
        ),
        SizedBox(height: sizes.passage),
        Semantics(
          liveRegion: true,
          child: Text(
            context.words.testMeReads,
            style: whereStyle(context, sizes),
          ),
        ),
      ],
    );
  }
}

class ToldWords extends StatelessWidget {
  const ToldWords(this.turn, this.round, {super.key});
  final TestTurn turn;
  final TestRound round;

  @override
  Widget build(BuildContext context) {
    final sizes = LineSizes.of(context), words = context.words;
    final judged = turn.judged;
    return ConstrainedBox(
      constraints: BoxConstraints(maxWidth: sizes.passage * 27),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: judged == null
            ? _compared(context, sizes, words)
            : [
                if (judged.covered.isNotEmpty) ...[
                  _heading(context, sizes, words.testMeCovered),
                  for (final point in judged.covered)
                    _point(context, sizes, point, covered: true),
                ],
                if (judged.left.isNotEmpty) ...[
                  if (judged.covered.isNotEmpty) SizedBox(height: sizes.edge),
                  _heading(context, sizes, words.testMeLeft),
                  for (final point in judged.left)
                    _point(context, sizes, point, covered: false),
                ],
              ],
      ),
    );
  }

  Widget _heading(BuildContext context, LineSizes sizes, String title) =>
      Padding(
        padding: EdgeInsets.only(bottom: sizes.passage * .6),
        child: Semantics(
          header: true,
          child: Text(
            title,
            textScaler: LinePlan.headingScale(context),
            style: type(
              sizes.verdict,
              weight: FontWeight.w700,
              color: Tones.of(context).ink,
              tracking: sizes.verdict * -.03,
              height: 1.1,
              optical: true,
            ),
          ),
        ),
      );

  List<Widget> _compared(
    BuildContext context,
    LineSizes sizes,
    ReaderStrings words,
  ) {
    final from = turn.question.from, ink = Tones.of(context).ink;
    return [
      _heading(context, sizes, words.testMeBook),
      Text(from.words, style: _book(sizes, ink)),
      if (TestWords(words).where(round, from) case final where?)
        Padding(
          padding: EdgeInsets.only(top: sizes.passage * .7),
          child: Text(where, style: whereStyle(context, sizes)),
        ),
      if (turn.said.isNotEmpty) ...[
        SizedBox(height: sizes.edge),
        Text(words.testMeHint, style: whereStyle(context, sizes)),
        SizedBox(height: sizes.passage * .3),
        Text(turn.said, style: _book(sizes, ink)),
      ],
    ];
  }

  TextStyle _book(LineSizes sizes, Color ink) =>
      type(sizes.passage, book: true, color: ink, height: 1.46, optical: true);

  Widget _point(
    BuildContext context,
    LineSizes sizes,
    CatchUpItem point, {
    required bool covered,
  }) {
    final ink = Tones.of(context).ink;
    final mark =
        sizes.passage * MediaQuery.textScalerOf(context).scale(1).clamp(1, 1.6);
    return Padding(
      padding: EdgeInsets.only(bottom: sizes.passage * .8),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: sizes.passage * .55,
        children: [
          Padding(
            padding: EdgeInsets.only(top: sizes.passage * .1),
            child: covered
                ? WpGlyph(Icons.check, size: mark, color: ink)
                : Container(
                    width: mark,
                    height: mark,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      border: Border.all(color: ink, width: mark * .09),
                    ),
                  ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  point.words,
                  style: type(
                    sizes.passage * .95,
                    weight: FontWeight.w600,
                    color: ink,
                    tracking: -.4,
                  ),
                ),
                if (!covered)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(
                      point.from.words,
                      style: _book(
                        sizes,
                        ink.withValues(alpha: .78),
                      ).copyWith(fontSize: sizes.passage * .82),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
