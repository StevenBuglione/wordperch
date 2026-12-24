import 'package:material_ui/material_ui.dart';

import 'press.dart';
import 'tones.dart';

class Shortened extends StatelessWidget {
  const Shortened(
    this.summary, {
    required this.style,
    required this.label,
    required this.more,
    required this.open,
    this.lines = 4,
    super.key,
  });
  final String summary, label, more;
  final TextStyle style;
  final int lines;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final flat = summary.replaceAll(RegExp(r'\s+'), ' ');
      final ending = TextSpan(
        text: '…  ',
        style: style,
        children: [
          TextSpan(
            text: more,
            style: style.copyWith(
              color: Tones.of(context).ink,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      );
      final measure = TextPainter(
        text: ending,
        textDirection: Directionality.of(context),
        textScaler: MediaQuery.textScalerOf(context),
        maxLines: lines,
      )..layout(maxWidth: box.maxWidth);
      final room = measure.width;
      measure
        ..text = TextSpan(text: flat, style: style)
        ..layout(maxWidth: box.maxWidth);
      if (!measure.didExceedMaxLines) {
        measure.dispose();
        return SizedBox(
          width: double.infinity,
          child: Text(summary, style: style),
        );
      }
      final last = measure.computeLineMetrics().last;
      final end = measure
          .getPositionForOffset(
            Offset(box.maxWidth - room - 8, last.baseline - last.ascent / 2),
          )
          .offset;
      measure.dispose();
      final space = flat.lastIndexOf(' ', end);
      final kept = flat
          .substring(0, space > 0 ? space : end)
          .replaceFirst(RegExp(r'[\s.,;:]+$'), '');
      return Press(
        label,
        open,
        SizedBox(
          width: double.infinity,
          child: Text.rich(
            TextSpan(text: kept, style: style, children: [ending]),
            maxLines: lines,
          ),
        ),
        radius: 8,
        grow: false,
      );
    },
  );
}
