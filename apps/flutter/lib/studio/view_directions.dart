import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/symbol_pen.dart';

typedef Trio = (String, List<void Function(SymbolPen)>);

const trios = <Trio>[
  ('A  One sheet', [_sheetPage, _sheetListen, _sheetFocus]),
  ('B  Lines', [_linePage, _lineListen, _lineFocus]),
  ('C  Objects', [_book, _phones, _word]),
];

class ViewDirections extends StatelessWidget {
  const ViewDirections({super.key});

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 20),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (_, draws) in trios) ...[
          Row(
            children: [
              for (final draw in draws)
                Padding(
                  padding: const EdgeInsets.only(right: 20),
                  child: GlassSurface(
                    child: SizedBox.square(
                      dimension: 44,
                      child: Center(
                        child: CustomPaint(
                          size: const Size.square(24),
                          painter: _DraftPainter(draw, Tones.of(context).ink),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
          gap(24),
        ],
      ],
    ),
  );
}

class _DraftPainter extends CustomPainter {
  const _DraftPainter(this.draw, this.ink);
  final void Function(SymbolPen pen) draw;
  final Color ink;

  @override
  void paint(Canvas canvas, Size size) {
    final pen = SymbolPen();
    draw(pen);
    paintSymbol(
      canvas,
      size,
      ink,
      joined(pen.parts),
      SymbolWeight.regular.stroke(size.width),
    );
  }

  @override
  bool shouldRepaint(_DraftPainter old) => old.draw != draw || old.ink != ink;
}

void _frame(SymbolPen pen) => pen.box(5.5, 3.6, 18.5, 20.4, 2.9);

void _sheetPage(SymbolPen pen) {
  _frame(pen);
  pen
    ..line(9, 8.4, 15, 8.4)
    ..line(9, 12, 15, 12)
    ..line(9, 15.6, 12.6, 15.6);
}

void _sheetListen(SymbolPen pen) {
  _frame(pen);
  pen
    ..line(9, 10.6, 9, 13.4)
    ..line(12, 8.2, 12, 15.8)
    ..line(15, 10.6, 15, 13.4);
}

void _sheetFocus(SymbolPen pen) {
  _frame(pen);
  pen.line(9.3, 12, 14.7, 12, weight: 2.3);
}

void _linePage(SymbolPen pen) => pen
  ..line(4.6, 5.7, 19.4, 5.7)
  ..line(4.6, 9.9, 19.4, 9.9)
  ..line(4.6, 14.1, 19.4, 14.1)
  ..line(4.6, 18.3, 13, 18.3);

void _lineListen(SymbolPen pen) => pen
  ..line(4.6, 10, 4.6, 14)
  ..line(9.5, 5.7, 9.5, 18.3)
  ..line(14.5, 8, 14.5, 16)
  ..line(19.4, 10, 19.4, 14);

void _lineFocus(SymbolPen pen) => pen
  ..line(8, 5.7, 16, 5.7)
  ..line(5.4, 12, 18.6, 12, weight: 2.4)
  ..line(8, 18.3, 16, 18.3);

void _book(SymbolPen pen) => pen
  ..trace(
    'M12 7.2C10.3 5.9 7.8 5.3 5 5.3Q3.4 5.3 3.4 6.9V15.7Q3.4 17.2 4.9 17.2'
    'C7.8 17.2 10.3 17.7 12 19',
  )
  ..trace(
    'M12 7.2C13.7 5.9 16.2 5.3 19 5.3Q20.6 5.3 20.6 6.9V15.7'
    'Q20.6 17.2 19.1 17.2C16.2 17.2 13.7 17.7 12 19',
  )
  ..line(12, 7.2, 12, 19);

void _phones(SymbolPen pen) => pen
  ..trace('M4.2 15.4V12.2A7.8 7.8 0 0 1 19.8 12.2V15.4')
  ..line(5.4, 15.4, 5.4, 18, weight: 2.6)
  ..line(18.6, 15.4, 18.6, 18, weight: 2.6);

void _word(SymbolPen pen) => pen
  ..line(4.9, 5.6, 19.1, 5.6)
  ..line(7.8, 12, 16.2, 12, weight: 2.4)
  ..line(4.9, 18.4, 19.1, 18.4);
