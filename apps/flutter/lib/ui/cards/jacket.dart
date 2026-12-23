import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../typography.dart';

class Jacket extends StatelessWidget {
  const Jacket(this.cover, {this.width = 74, this.radius = 7, super.key});
  final String cover;
  final double width, radius;

  static const paint = 'paint:';
  static bool painted(String cover) => cover.startsWith(paint);

  static (String, String, Color, Color) read(String cover) {
    final parts = cover.substring(6).split('|');
    final (top, low) = switch (parts.elementAtOrNull(2)) {
      'sea' => (const Color(0xff2a7ba6), const Color(0xff0a2536)),
      'gold' => (const Color(0xffc99a45), const Color(0xff4a2d10)),
      'plum' => (const Color(0xff8358b5), const Color(0xff25143b)),
      'rust' => (const Color(0xffbd5f3b), const Color(0xff3b150c)),
      _ => (const Color(0xff4d8f63), const Color(0xff10291b)),
    };
    return (parts.first, parts.elementAtOrNull(1) ?? '', top, low);
  }

  @override
  Widget build(BuildContext context) {
    final height = width * 1.5;
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        boxShadow: [
          BoxShadow(
            color: const Color(0x90000000),
            blurRadius: width * .32,
            offset: Offset(0, width * .16),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(radius),
        child: painted(cover)
            ? _paint(height)
            : Image.asset(
                cover,
                width: width,
                height: height,
                fit: BoxFit.cover,
              ),
      ),
    );
  }

  Widget _paint(double height) {
    final (title, author, top, low) = read(cover);
    final longest = title.split(' ').fold(0, (a, w) => math.max(a, w.length));
    final size = width * math.min(.155, 1.32 / math.max(longest, 1));
    return Container(
      width: width,
      height: height,
      padding: EdgeInsets.all(width * .11),
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [top, low],
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: FittedBox(
              alignment: Alignment.topLeft,
              fit: BoxFit.scaleDown,
              child: SizedBox(
                width: width * .78,
                child: Text(
                  title,
                  textScaler: TextScaler.noScaling,
                  style: type(
                    size,
                    book: true,
                    weight: FontWeight.w600,
                    color: const Color(0xfffdf6e6),
                    height: 1.08,
                  ),
                ),
              ),
            ),
          ),
          Text(
            author,
            maxLines: 1,
            textScaler: TextScaler.noScaling,
            style: type(
              width * .085,
              color: const Color(0xc8fdf6e6),
              height: 1.2,
            ),
          ),
        ],
      ),
    );
  }
}
