import 'package:flutter/widgets.dart';

import '../ui/typography.dart';

String keptTogether(BuildContext context, String time, double size) {
  final wide = MediaQuery.textScalerOf(context).scale(size) * .56 * time.length;
  return wide > MediaQuery.sizeOf(context).width * .7
      ? time
      : time.replaceAll(' ', '\u00a0');
}

class Facts extends StatelessWidget {
  const Facts(
    this.parts,
    this.size, {
    required this.color,
    this.tracking = 0,
    this.height = 1.26,
    this.lines,
    super.key,
  });
  final List<String> parts;
  final double size, tracking, height;
  final Color color;
  final int? lines;

  static String joined(List<String> parts) => parts.join(' · ');

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final whole = joined(parts);
      final apart = parts.length > 1 && _wide(context, whole) > room.maxWidth;
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 2,
        children: [
          for (final line in apart ? parts : [whole])
            text(
              line,
              size,
              height: height,
              tracking: tracking,
              lines: lines,
              color: color,
            ),
        ],
      );
    },
  );

  double _wide(BuildContext context, String line) {
    final painter = TextPainter(
      text: TextSpan(
        text: line,
        style: type(
          size,
          optical: true,
          tracking: tracking,
          weight: MediaQuery.boldTextOf(context) ? FontWeight.w600 : null,
        ),
      ),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
    )..layout();
    final width = painter.width;
    painter.dispose();
    return width;
  }
}
