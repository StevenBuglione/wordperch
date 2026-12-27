import 'package:material_ui/material_ui.dart';

import 'text_ruler.dart';
import 'tones.dart';
import 'typography.dart';
import 'unbroken.dart';

class WholeWords extends StatelessWidget {
  const WholeWords(
    this.words,
    this.size, {
    required this.room,
    this.weight,
    this.tracking = 0,
    this.height = 1.2,
    this.color,
    this.lines,
    this.align,
    this.book = false,
    this.heading = false,
    super.key,
  });
  final String words;
  final double size, room, tracking, height;
  final FontWeight? weight;
  final Color? color;
  final int? lines;
  final TextAlign? align;
  final bool book, heading;

  Widget _at(double size, double tracking) => Builder(
    builder: (context) => text(
      words,
      size,
      weight: weight,
      tracking: tracking,
      height: height,
      color: color ?? Tones.of(context).ink,
      lines: lines,
      align: align,
      book: book,
      optical: true,
      heading: heading,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final ruler = TextRuler(context);
    final fit = ruler.fit(
      words,
      size,
      room: room,
      weight: weight,
      tracking: tracking,
      book: book,
    );
    final scaled = ruler.scaler.scale(size);
    ruler.dispose();
    return fit == 1
        ? _at(size, tracking)
        : MediaQuery.withNoTextScaling(
            child: Unbroken(
              child: _at(scaled * fit, tracking * scaled / size * fit),
            ),
          );
  }
}
