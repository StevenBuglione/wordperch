import 'dart:ui';

const frameWidth = 393.0;
const logoScale = .385;
const perchX = frameWidth / 2;
const perchY = 374.0;
const openingEnd = 3.4;

Path drawnPath(String commands) {
  final path = Path();
  for (final part in RegExp('([MCLZ])([^MCLZ]*)').allMatches(commands)) {
    final at = [
      for (final n in RegExp(r'-?[\d.]+').allMatches(part[2]!))
        double.parse(n[0]!),
    ];
    switch (part[1]) {
      case 'M':
        path.moveTo(at[0], at[1]);
      case 'L':
        path.lineTo(at[0], at[1]);
      case 'C':
        for (var i = 0; i + 5 < at.length; i += 6) {
          path.cubicTo(
            at[i],
            at[i + 1],
            at[i + 2],
            at[i + 3],
            at[i + 4],
            at[i + 5],
          );
        }
      default:
        path.close();
    }
  }
  return path;
}

const _outline =
    'M280 601C325 503 429 462 487 406C538 356 553 301 600 280'
    'C643 259 679 278 709 304C713 308 743 314 765 320'
    'C704 332 685 369 686 418C691 509 641 583 549 615'
    'C540 618 537 621 533 635C524 671 520 708 516 749'
    'C510 708 507 671 498 635C494 623 489 620 477 620'
    'L422 620C531 576 611 526 616 425C582 505 509 529 442 540'
    'C381 549 325 568 280 601Z';

final Path birdShape = drawnPath(
  '${_outline}M646 320C646 300 676 300 676 320C676 341 646 341 646 320Z',
)..fillType = PathFillType.evenOdd;

final Path wingShape = drawnPath(
  'M650 450C625 330 520 185 322 92C332 140 340 172 356 205'
  'C326 192 300 188 270 190C298 238 322 266 352 292'
  'C330 290 308 294 286 304C350 400 455 500 560 524'
  'C615 534 655 500 650 450Z',
);

final Path aboveBook = Path()
  ..moveTo(-400, -900)
  ..lineTo(1500, -900)
  ..lineTo(1500, 728)
  ..lineTo(871, 728)
  ..cubicTo(740, 664, 567, 686, 516, 774)
  ..cubicTo(469, 686, 285, 662, 151, 728)
  ..lineTo(-400, 728)
  ..close();

const leftPage = [
  Offset(151, 728),
  Offset(223, 611),
  Offset(426, 605),
  Offset(516, 748),
  Offset(516, 774),
  Offset(469, 686),
  Offset(285, 662),
  Offset(151, 728),
];
const rightPage = [
  Offset(516, 748),
  Offset(586, 613),
  Offset(790, 599),
  Offset(871, 727),
  Offset(740, 663),
  Offset(567, 685),
  Offset(516, 774),
];

const birdCorners = [
  Offset(280, 601),
  Offset(379, 488),
  Offset(487, 406),
  Offset(545, 332),
  Offset(600, 280),
  Offset(659, 274),
  Offset(709, 304),
  Offset(765, 320),
  Offset(702, 355),
  Offset(686, 418),
  Offset(654, 539),
  Offset(549, 615),
  Offset(533, 635),
  Offset(516, 749),
  Offset(498, 635),
  Offset(477, 620),
  Offset(422, 620),
  Offset(558, 544),
  Offset(616, 425),
  Offset(541, 508),
  Offset(442, 540),
  Offset(355, 562),
];

Offset onStage(Offset logo) => Offset(
  perchX + (logo.dx - 516) * logoScale,
  perchY + (logo.dy - 774) * logoScale,
);
