import 'package:material_ui/material_ui.dart';

import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/test_me/flight.dart';
import 'lit_words.dart';
import 'plan.dart';
import 'run.dart';

class NamesAnswer extends StatefulWidget {
  const NamesAnswer(
    this.run,
    this.turn,
    this.plan, {
    required this.gone,
    required this.lifted,
    super.key,
  });
  final TestRun run;
  final TestTurn turn;
  final LinePlan plan;
  final double gone;
  final bool lifted;

  @override
  State<NamesAnswer> createState() => _NamesAnswerState();
}

class _NamesAnswerState extends State<NamesAnswer> {
  int? _focused;

  void _choose(int index) => widget.run.answer(
    TestAnswer.voice(widget.turn.question.choices[index].id),
  );

  double _strength(int index, {required bool lit, required bool any}) {
    final given = widget.turn.given?.voice, gone = widget.gone;
    if (given == null) return lit ? 1 : (any ? .4 : .66);
    final id = widget.turn.question.choices[index].id;
    if (id == widget.turn.question.answer.first) {
      return widget.lifted ? 0 : .5 + .5 * gone;
    }
    return (id == given ? 1 : .5) * (1 - gone);
  }

  @override
  Widget build(BuildContext context) {
    final plan = widget.plan, choices = widget.turn.question.choices;
    final open = widget.turn.given == null;
    return Positioned.fromRect(
      rect: plan.answers,
      child: LitColumn(
        count: choices.length,
        row: plan.row,
        enabled: open,
        choose: _choose,
        child: (over) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (i, choice) in choices.indexed)
              LitWords(
                choice.text,
                () => _choose(i),
                key: ValueKey(choice.id),
                over: over == i,
                enabled: open,
                first: i == 0,
                focused: (on) => setState(() {
                  if (on) _focused = i;
                  if (!on && _focused == i) _focused = null;
                }),
                builder: (context, {required lit}) => SizedBox(
                  height: plan.row,
                  child: _word(
                    context,
                    choice.text,
                    lit: lit,
                    strength: _strength(
                      i,
                      lit: lit,
                      any: over != null || _focused != null,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  Widget _word(
    BuildContext context,
    String name, {
    required bool lit,
    required double strength,
  }) {
    final open = widget.turn.given == null;
    return AnimatedScale(
      scale: lit ? 1.07 : 1,
      alignment: Alignment.centerLeft,
      duration: motion(context, 260),
      curve: curve,
      child: AnimatedOpacity(
        opacity: strength.clamp(0, 1),
        duration: open ? motion(context, 180) : Duration.zero,
        child: Align(
          alignment: Alignment.centerLeft,
          child: Text(
            name,
            maxLines: 1,
            softWrap: false,
            textScaler: TextScaler.noScaling,
            style: LineFlight.nameStyle(
              widget.plan.nameSize(name),
              Tones.of(context).ink,
            ),
          ),
        ),
      ),
    );
  }
}
