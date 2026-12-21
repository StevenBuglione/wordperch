import 'package:material_ui/material_ui.dart';

import 'tones.dart';

Widget gap(double n) => SizedBox(width: n, height: n);
BoxDecoration pane({double radius = 100, Color fill = glass, Color? line}) =>
    BoxDecoration(
      color: fill,
      borderRadius: BorderRadius.circular(radius),
      border: line == null ? null : Border.all(color: line),
    );
Widget between(List<Widget> children) =>
    Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: children);

BoxDecoration controlSurface(bool split) => split
    ? pane(fill: const Color(0xdb0a0a0b), line: const Color(0x14ffffff))
    : BoxDecoration(
        borderRadius: BorderRadius.circular(100),
        gradient: const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff29292b), Color(0xff1c1c1e), Color(0xff29292b)],
        ),
        border: Border.all(color: const Color(0x18ffffff)),
      );
