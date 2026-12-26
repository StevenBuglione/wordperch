import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'text_ruler.dart';
import 'tones.dart';
import 'typography.dart';

String nameWithin(
  BuildContext context,
  String name,
  double size, {
  required double room,
  String Function(String name)? line,
  double tracking = 0,
  double height = 1.26,
  int lines = 2,
}) {
  if (!room.isFinite) return name;
  final ruler = TextRuler(context);
  double tall(String words, double room) =>
      ruler.height(words, size, room: room, tracking: tracking, height: height);
  final most = tall(List.filled(lines, 'Ag').join('\n'), 10000) + .5;
  bool fits(String name) =>
      tall((line?.call(name) ?? name).split('\n').first, room) <= most;
  var said = name, end = name.length;
  while (!fits(said)) {
    end = name.lastIndexOf(' ', end - 1);
    if (end <= 0) break;
    said = '${name.substring(0, end).replaceFirst(_loose, '')}…';
  }
  ruler.dispose();
  return said;
}

final _loose = RegExp(r'[\s,;:.–—-]+$');

class NamedLine extends StatelessWidget {
  const NamedLine(
    this.name,
    this.size, {
    this.line,
    this.lines = 2,
    this.color,
    this.align,
    this.phone,
    this.tracking = 0,
    this.height = 1.26,
    super.key,
  });
  final String name;
  final String Function(String name)? line;
  final double size, tracking, height;
  final int lines;
  final Color? color;
  final TextAlign? align;
  final PhoneText? phone;

  @override
  Widget build(BuildContext context) {
    final shown = displayOf(context).mobile ? phone?.size ?? size : size;
    return LayoutBuilder(
      builder: (context, box) {
        final name = nameWithin(
          context,
          this.name,
          shown,
          room: box.maxWidth,
          line: line,
          tracking: tracking,
          height: height,
          lines: lines,
        );
        return text(
          line?.call(name) ?? name,
          shown,
          color: color ?? Tones.of(context).ink,
          align: align,
          tracking: tracking,
          height: height,
          lines: lines == 1 ? 1 : null,
        );
      },
    );
  }
}
