import 'package:flutter/widgets.dart';

class Balanced extends StatelessWidget {
  const Balanced(this.words, this.style, {super.key});
  final String words;
  final TextStyle style;

  (double, double) _fit(BuildContext context, double most) {
    final scaler = MediaQuery.textScalerOf(context);
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout();
    if (painter.minIntrinsicWidth > most) {
      final fit = most / painter.minIntrinsicWidth * .98;
      painter.dispose();
      return (most, fit);
    }
    painter.layout(maxWidth: most);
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
    return (high, 1);
  }

  Widget _drawn(BuildContext context, double most) {
    final (width, fit) = _fit(context, most);
    return SizedBox(
      width: width,
      child: Text(
        words,
        textAlign: TextAlign.center,
        style: style,
        textScaler: fit == 1
            ? null
            : TextScaler.linear(
                MediaQuery.textScalerOf(context).scale(style.fontSize!) /
                    style.fontSize! *
                    fit,
              ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) =>
        Center(heightFactor: 1, child: _drawn(context, room.maxWidth)),
  );
}
