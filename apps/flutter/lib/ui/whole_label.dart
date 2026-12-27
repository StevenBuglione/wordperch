import 'package:material_ui/material_ui.dart';

import 'hint_ink.dart';
import 'unbroken.dart';
import 'worded_end.dart';

class WholeLabel extends StatelessWidget {
  const WholeLabel(this.words, {this.style, super.key});
  final String words;
  final TextStyle? style;

  static (String?, Widget?) of(
    BuildContext context,
    String words, [
    TextStyle? style,
  ]) => stacksRows(context)
      ? (null, WholeLabel(words, style: style))
      : (words, null);

  @override
  Widget build(BuildContext context) =>
      FitLine(Text(words, style: style, maxLines: 1, softWrap: false));
}

class FitLine extends StatelessWidget {
  const FitLine(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      stacksRows(context) ? Unbroken(line: true, child: child) : child;
}

InputDecoration labelled(BuildContext context, String words, {Widget? end}) {
  final (plain, whole) = WholeLabel.of(context, words);
  return InputDecoration(labelText: plain, label: whole, suffixIcon: end);
}

(String?, Widget?) hinted(BuildContext context, String words) => WholeLabel.of(
  context,
  words,
  Theme.of(context).textTheme.bodyLarge?.copyWith(color: hintInk(context)),
);
