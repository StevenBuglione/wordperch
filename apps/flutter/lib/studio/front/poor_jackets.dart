import 'package:material_ui/material_ui.dart';

import 'books.dart';
import 'printed_jacket.dart';

class PoorJacket {
  const PoorJacket._(this.paint);
  final void Function(Canvas canvas, Size size) paint;

  static PoorJacket? of(FrontBook book) => switch (book.jacket) {
    Jacket.page => const PoorJacket._(_page),
    Jacket.clipArt => const PoorJacket._(_device),
    Jacket.printed => PoorJacket._((c, s) => printedJacket(c, s, book)),
    Jacket.titlePage => PoorJacket._((c, s) => _titlePage(c, s, book)),
    _ => null,
  };

  static void _page(Canvas c, Size s) {
    c.drawRect(Offset.zero & s, Paint()..color = const Color(0xfffdfdfb));
    final ink = Paint()..color = const Color(0xff55534f);
    for (var line = 0; line < 27; line++) {
      final short = line % 6 == 5 ? .34 : .74 - (line * 7 % 5) * .006;
      if (line == 3 || line == 4) continue;
      c.drawRect(
        Rect.fromLTWH(s.width * .13, 70 + line * 18.5, s.width * short, 3.4),
        ink,
      );
    }
  }

  static void _device(Canvas c, Size s) {
    c.drawRect(Offset.zero & s, Paint()..color = const Color(0xfff2f6fc));
    final body = RRect.fromRectAndRadius(
      Rect.fromLTWH(24, 20, s.width - 48, s.height - 40),
      const Radius.circular(54),
    );
    c.drawRRect(
      body,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff9ccbfa), Color(0xff3f83d8)],
        ).createShader(body.outerRect),
    );
    c.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(66, 66, s.width - 132, s.height * .62),
        const Radius.circular(14),
      ),
      Paint()..color = const Color(0xffdcebfd),
    );
    c.drawCircle(
      Offset(s.width / 2, s.height * .87),
      26,
      Paint()..color = const Color(0xffd6e7fb),
    );
  }

  static void _titlePage(Canvas c, Size s, FrontBook book) {
    c.drawRect(Offset.zero & s, Paint()..color = const Color(0xfffbfaf6));
    void line(String words, double size, double top) {
      final painter = TextPainter(
        text: TextSpan(
          text: words,
          style: TextStyle(
            fontFamily: 'Newsreader',
            fontSize: size,
            color: const Color(0xff2b2a28),
          ),
        ),
        textAlign: TextAlign.center,
        textDirection: TextDirection.ltr,
      )..layout(maxWidth: s.width - 60);
      painter.paint(c, Offset((s.width - painter.width) / 2, top));
      painter.dispose();
    }

    line(book.title.toUpperCase(), 46, 110);
    line('A STUDY OF PROVINCIAL LIFE', 17, 180);
    line(book.author.toUpperCase(), 24, 320);
    line('WILLIAM BLACKWOOD AND SONS', 14, 560);
  }
}
