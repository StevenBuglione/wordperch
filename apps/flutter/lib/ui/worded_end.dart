import 'package:material_ui/material_ui.dart';

abstract interface class WordedEnd {}

bool stacksRows(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(10) > 16;

bool endsBelow(BuildContext context, Widget? end) =>
    stacksRows(context) &&
    (end is WordedEnd || end is TextButton || end is Text);

class EndBelow extends StatelessWidget {
  const EndBelow(this.end, {super.key});
  final Widget end;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 6, bottom: 4),
    child: Align(
      alignment: AlignmentDirectional.centerStart,
      heightFactor: 1,
      child: end,
    ),
  );
}
