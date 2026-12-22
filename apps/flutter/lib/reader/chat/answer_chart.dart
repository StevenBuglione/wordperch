import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../../domain/answer_chart.dart';
import '../../kit.dart';

class AnswerChart extends StatelessWidget {
  const AnswerChart(this.rows, this.size, {super.key});
  final List<ChartRow> rows;
  final double size;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final most = rows.map((row) => row.amount).reduce(max);
    return Container(
      decoration: pane(radius: 12, fill: tones.surface(context)),
      padding: EdgeInsets.all(size * .8),
      child: Column(
        spacing: size * .7,
        children: [
          for (final row in rows)
            MergeSemantics(
              child: Column(
                spacing: size * .3,
                children: [
                  Row(
                    spacing: size * .6,
                    children: [
                      Expanded(child: text(row.label, size * .88, lines: 2)),
                      text(row.value, size * .88, color: tones.secondary),
                    ],
                  ),
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: FractionallySizedBox(
                      widthFactor: most > 0
                          ? (row.amount / most).clamp(.01, 1.0)
                          : .01,
                      child: Container(
                        height: size * .4,
                        decoration: BoxDecoration(
                          color: tones.accent,
                          borderRadius: BorderRadius.circular(size * .2),
                        ),
                      ),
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
