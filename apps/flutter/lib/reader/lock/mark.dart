import 'package:material_ui/material_ui.dart';

import '../../ui/wp_symbol.dart';

class WordPerchMark extends StatelessWidget {
  const WordPerchMark(this.size, {super.key});
  final double size;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: DecoratedBox(
      decoration: BoxDecoration(
        color: Colors.black,
        borderRadius: BorderRadius.circular(size * .23),
        border: Border.all(color: const Color(0x26ffffff), width: .6),
      ),
      child: CustomPaint(size: Size.square(size), painter: const _Mark()),
    ),
  );
}

class _Mark extends CustomPainter {
  const _Mark();

  static final _bird = decodeVector([
    'M280 601C325 503 429 462 487 406C538 356 553 301 600 280C643 259 679 278 709 304C713 308 743 314 765 320C704 332 685 369 686 418C691 509 641 583 549 615C540 618 537 621 533 635C524 671 520 708 516 749C510 708 507 671 498 635C494 623 489 620 477 620L422 620C531 576 611 526 616 425C582 505 509 529 442 540C381 549 325 568 280 601Z',
    'M646 320C646 300 676 300 676 320C676 341 646 341 646 320Z',
  ])..fillType = PathFillType.evenOdd;
  static final _book = decodeVector([
    'M151 728C223 611 426 605 516 748C586 613 790 599 871 727C740 663 567 685 516 774C469 686 285 662 151 728Z',
  ]);
  static const _gold = LinearGradient(
    colors: [
      Color(0xffcc8730),
      Color(0xfff4b449),
      Color(0xfffff29d),
      Color(0xffffd36b),
      Color(0xffe7aa43),
      Color(0xfff5c362),
      Color(0xffecb04a),
      Color(0xfffff199),
      Color(0xffffce62),
      Color(0xffd39034),
    ],
    stops: [0, .13, .23, .35, .48, .56, .67, .8, .91, 1],
  );

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    canvas.scale(size.width / 1024);
    canvas.drawPath(_bird, Paint()..color = const Color(0xfff7f6f7));
    canvas.drawPath(
      _book,
      Paint()
        ..shader = _gold.createShader(const Rect.fromLTRB(151, 669, 871, 728)),
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_Mark oldDelegate) => false;
}
