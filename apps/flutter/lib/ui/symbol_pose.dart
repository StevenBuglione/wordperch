import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui';

import 'symbol_pen.dart';
import 'symbols_reading.dart';
import 'wp_symbol.dart';

typedef Strand = ({List<Offset> points, double weight});

final class SymbolPose {
  const SymbolPose({
    this.strands = const [],
    this.solids = const [],
    this.hollow = 0,
  });

  final List<Strand> strands;
  final List<List<Corner>> solids;
  final double hollow;

  static SymbolPose? of(WpSymbol symbol) => _poses[symbol];

  bool reaches(SymbolPose other) =>
      strands.length == other.strands.length &&
      solids.length == other.solids.length &&
      [
        for (var i = 0; i < solids.length; i++)
          solids[i].length == other.solids[i].length,
      ].every((same) => same);

  SymbolPose toward(SymbolPose other, double t) => SymbolPose(
    strands: [
      for (var i = 0; i < strands.length; i++)
        (
          points: [
            for (var j = 0; j < strands[i].points.length; j++)
              Offset.lerp(strands[i].points[j], other.strands[i].points[j], t)!,
          ],
          weight: math.max(
            0,
            lerpDouble(strands[i].weight, other.strands[i].weight, t)!,
          ),
        ),
    ],
    solids: [
      for (var i = 0; i < solids.length; i++)
        [
          for (var j = 0; j < solids[i].length; j++)
            _between(solids[i][j], other.solids[i][j], t),
        ],
    ],
    hollow: lerpDouble(hollow, other.hollow, t)!.clamp(0, 1),
  );

  List<SymbolPart> parts() => [
    for (final strand in strands)
      if (strand.weight > .02)
        (
          path: Path()..addPolygon(strand.points, false),
          ink: SymbolInk.line,
          weight: strand.weight,
        ),
    for (final solid in solids) ..._solid(roundedShape(solid)),
  ];

  List<SymbolPart> _solid(Path shape) {
    if (hollow >= 1) return [(path: shape, ink: SymbolInk.line, weight: 1)];
    if (hollow <= 0) return [(path: shape, ink: SymbolInk.solid, weight: 1)];
    final middle = shape.getBounds().center;
    final hole = shape
        .shift(-middle)
        .transform(
          Float64List.fromList([
            ...[hollow, 0, 0, 0],
            ...[0, hollow, 0, 0],
            ...[0, 0, 1, 0],
            ...[middle.dx, middle.dy, 0, 1],
          ]),
        );
    final band = Path()
      ..fillType = PathFillType.evenOdd
      ..addPath(shape, Offset.zero)
      ..addPath(hole, Offset.zero);
    return [
      (path: band, ink: SymbolInk.flat, weight: 1),
      (path: shape, ink: SymbolInk.line, weight: 1),
    ];
  }
}

Corner _between(Corner a, Corner b, double t) => (
  lerpDouble(a.$1, b.$1, t)!,
  lerpDouble(a.$2, b.$2, t)!,
  math.max(0, lerpDouble(a.$3, b.$3, t)!),
);

const _steps = 28;

List<Offset> _sample(String commands) {
  final metric = decodeVector([commands]).computeMetrics().first;
  return [
    for (var i = 0; i <= _steps; i++)
      metric.getTangentForOffset(metric.length * i / _steps)!.position,
  ];
}

List<Strand> _mirrored(List<(String, double)> half) => [
  for (final (commands, weight) in half)
    for (final flip in const [false, true])
      (
        points: [
          for (final point in _sample(commands))
            flip ? Offset(symbolGrid - point.dx, point.dy) : point,
        ],
        weight: weight,
      ),
];

Strand _bar(double ax, double ay, double bx, double by, [double weight = 1]) =>
    (points: [Offset(ax, ay), Offset(bx, by)], weight: weight);

final _poses = <WpSymbol, SymbolPose>{
  WpSymbol.viewFocus: SymbolPose(
    strands: _mirrored(const [
      ('M12 5.6H4.9', 1),
      ('M12 12H7.8', 2.4),
      ('M12 18.4H4.9', 1),
    ]),
  ),
  WpSymbol.viewListen: SymbolPose(
    strands: _mirrored(const [
      ('M12 4.4A7.8 7.8 0 0 0 4.2 12.2V15.4', 1),
      ('M5.4 15.4V18', 2.6),
      ('M5.4 18Q4.2 18 4.2 16.8V15.4', 1),
    ]),
  ),
  WpSymbol.viewPage: SymbolPose(
    strands: _mirrored(const [
      ('M12 7.2C10.3 5.9 7.8 5.3 5 5.3Q3.4 5.3 3.4 6.9V11.3', 1),
      ('M12 7.2V19', 1),
      ('M12 19C10.3 17.7 7.8 17.2 4.9 17.2Q3.4 17.2 3.4 15.7V11.3', 1),
    ]),
  ),
  WpSymbol.more: SymbolPose(
    strands: [
      for (final x in const [5.5, 18.5])
        for (final lean in const [-.01, .01])
          _bar(x, 12 + lean, x + .01, 12, 2),
      _bar(11.99, 12, 12.01, 12, 2),
    ],
  ),
  WpSymbol.close: SymbolPose(
    strands: [
      for (final x in const [6.6, 17.4])
        for (final y in const [6.6, 17.4]) _bar(x, y, 12, 12),
      _bar(11.99, 12, 12.01, 12),
    ],
  ),
  WpSymbol.bookmark: const SymbolPose(solids: [ribbon], hollow: 1),
  WpSymbol.bookmarkFilled: const SymbolPose(solids: [ribbon]),
  WpSymbol.play: const SymbolPose(solids: playHalves),
  WpSymbol.pause: const SymbolPose(solids: pauseHalves),
};
