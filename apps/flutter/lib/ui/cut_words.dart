import 'package:material_ui/material_ui.dart';

class CutWords extends StatelessWidget {
  const CutWords(this.words, this.style, {this.lines, super.key});
  final String words;
  final TextStyle style;
  final int? lines;

  static const _dots = '…';
  static final _loose = RegExp(r'[\s,;:.–—-]+$');

  static String on(
    BuildContext context,
    String words,
    TextStyle style, {
    required double room,
    int? lines,
  }) => cut(
    words,
    MediaQuery.boldTextOf(context)
        ? style.merge(const TextStyle(fontWeight: FontWeight.bold))
        : style,
    lines: lines,
    room: room,
    scaler: MediaQuery.textScalerOf(context),
    direction: Directionality.of(context),
  );

  static String cut(
    String words,
    TextStyle style, {
    required double room,
    int? lines,
    TextScaler scaler = TextScaler.noScaling,
    TextDirection direction = TextDirection.ltr,
  }) {
    if (!room.isFinite) return words;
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

    bool lonely(String said) {
      if (!said.endsWith(_dots)) return false;
      final last = painter.getLineBoundary(
        TextPosition(offset: said.length - 1),
      );
      return last.start > 0 && !last.textInside(said).trim().contains(' ');
    }

    var said = words;
    var whole = fits(words);
    if (!whole || lonely(words)) {
      var end = whole
          ? words.length
          : painter
                .getPositionForOffset(Offset(room, painter.height - 1))
                .offset;
      do {
        end = words.lastIndexOf(' ', end - 1);
        if (end <= 0) break;
        said = '${words.substring(0, end).replaceFirst(_loose, '')}$_dots';
        whole = fits(said);
      } while (!whole || lonely(said));
    }
    painter.dispose();
    return said;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final said = on(context, words, style, lines: lines, room: box.maxWidth);
      return Text(
        said,
        semanticsLabel: said == words ? null : words,
        style: style,
        maxLines: lines,
        overflow: lines == null ? null : TextOverflow.ellipsis,
      );
    },
  );
}
