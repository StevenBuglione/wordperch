import 'dart:math';

import 'package:material_ui/material_ui.dart';

class Balanced extends StatelessWidget {
  Balanced(String words, this.style, {super.key})
    : words = words.replaceAllMapped(
        RegExp(r'\b(\p{L}{1,3}\.) (?=\p{Lu})', unicode: true),
        (found) => '${found[1]}\u00a0',
      );
  final String words;
  final TextStyle style;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scaler = MediaQuery.textScalerOf(
        context,
      ).clamp(maxScaleFactor: 1.5);
      final text = TextPainter(
        text: TextSpan(text: words, style: style),
        textDirection: Directionality.of(context),
        textScaler: scaler,
      )..layout(maxWidth: box.maxWidth);
      final lines = text.computeLineMetrics().length;
      var wide = box.maxWidth;
      if (lines > 1 && lines < 5) {
        var least = max(box.maxWidth / 2, text.minIntrinsicWidth);
        while (wide - least > 4) {
          final middle = (wide + least) / 2;
          text.layout(maxWidth: middle);
          if (text.computeLineMetrics().length > lines) {
            least = middle;
          } else {
            wide = middle;
          }
        }
      }
      text.dispose();
      return Align(
        alignment: AlignmentDirectional.centerStart,
        heightFactor: 1,
        child: SizedBox(
          width: wide,
          child: Text(words, style: style, textScaler: scaler),
        ),
      );
    },
  );
}
