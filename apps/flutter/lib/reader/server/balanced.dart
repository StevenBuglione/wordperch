import 'package:flutter/widgets.dart';

class Balanced extends StatelessWidget {
  const Balanced(this.words, this.style, {super.key});
  final String words;
  final TextStyle style;

  double _width(BuildContext context, double most) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.textScalerOf(context),
    )..layout(maxWidth: most);
    final lines = painter.computeLineMetrics().length;
    var low = most / 2, high = most;
    while (lines > 1 && high - low > 2) {
      final middle = (low + high) / 2;
      painter.layout(maxWidth: middle);
      final fits =
          painter.computeLineMetrics().length <= lines &&
          painter.minIntrinsicWidth <= middle;
      if (fits) {
        high = middle;
      } else {
        low = middle;
      }
    }
    painter.dispose();
    return high;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) => Center(
      heightFactor: 1,
      child: SizedBox(
        width: _width(context, room.maxWidth),
        child: Text(words, textAlign: TextAlign.center, style: style),
      ),
    ),
  );
}
