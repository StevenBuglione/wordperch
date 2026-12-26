import 'package:material_ui/material_ui.dart';

class CutWords extends StatelessWidget {
  const CutWords(this.words, this.style, {required this.lines, super.key});
  final String words;
  final TextStyle style;
  final int lines;

  static final _loose = RegExp(r'[\s,;:.–—-]+$');

  static String cut(
    String words,
    TextStyle style, {
    required int lines,
    required double room,
    TextScaler scaler = TextScaler.noScaling,
    TextDirection direction = TextDirection.ltr,
  }) {
    final painter = TextPainter(
      textDirection: direction,
      textScaler: scaler,
      maxLines: lines,
    );
    bool fits(String said) {
      painter
        ..text = TextSpan(text: said, style: style)
        ..layout(maxWidth: room);
      return !painter.didExceedMaxLines;
    }

    var said = words;
    if (!fits(words)) {
      var end = painter
          .getPositionForOffset(Offset(room, painter.height - 1))
          .offset;
      do {
        end = words.lastIndexOf(' ', end - 1);
        if (end <= 0) break;
        said = '${words.substring(0, end).replaceFirst(_loose, '')}…';
      } while (!fits(said));
    }
    painter.dispose();
    return said;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => Text(
      cut(
        words,
        style,
        lines: lines,
        room: box.maxWidth,
        scaler: MediaQuery.textScalerOf(context),
        direction: Directionality.of(context),
      ),
      style: style,
      maxLines: lines,
      overflow: TextOverflow.ellipsis,
    ),
  );
}
