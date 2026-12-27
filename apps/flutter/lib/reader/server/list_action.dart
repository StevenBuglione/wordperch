import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'home_card.dart';
import 'settings_list.dart';

class ListAction extends StatelessWidget {
  const ListAction(this.title, this.icon, this.run, {super.key});
  final String title;
  final IconData icon;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) => SettingsLine(
    title,
    action: true,
    open: run,
    leading: SizedBox(
      width: ListMeasure.tile,
      child: WpGlyph(
        icon,
        size: 24,
        color: run == null
            ? Tones.of(context).secondary
            : Tones.of(context).accent,
      ),
    ),
  );
}

typedef ListStep = ({String words, VoidCallback? run});

class ListSteps extends StatelessWidget {
  const ListSteps(this.steps, {this.start = ListMeasure.text, super.key});
  final List<ListStep> steps;
  final double start;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.fromLTRB(start - 16, 2, 6, 2),
    child: Wrap(
      alignment: WrapAlignment.spaceBetween,
      children: [
        for (final step in steps)
          CardLater(step.words, step.run, align: TextAlign.start),
      ],
    ),
  );
}
