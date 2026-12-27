import 'package:flutter/widgets.dart';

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
  Widget build(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: AlignmentDirectional.centerStart,
    child: Text(words, style: style, maxLines: 1, softWrap: false),
  );
}
