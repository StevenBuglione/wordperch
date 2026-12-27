import 'package:flutter/widgets.dart';

import 'worded_end.dart';

class WholeLabel extends StatelessWidget {
  const WholeLabel(this.words, {super.key});
  final String words;

  static (String?, Widget?) of(BuildContext context, String words) =>
      stacksRows(context) ? (null, WholeLabel(words)) : (words, null);

  @override
  Widget build(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: AlignmentDirectional.centerStart,
    child: Text(words, maxLines: 1, softWrap: false),
  );
}
