import 'symbol_pen.dart';
import 'symbols_places.dart' show shoulders;

void drawSeriesFilled(SymbolPen pen) => pen
  ..box(2.9, 3.7, 10.6, 20.3, 1.3, ink: SymbolInk.solid)
  ..trace(
    'M14.2 5.6H15.1Q16.3 5.6 16.3 6.8V17.2Q16.3 18.4 15.1 18.4H14.2Z',
    ink: SymbolInk.solid,
  )
  ..trace(
    'M19.9 7.4H20.2Q21.2 7.4 21.2 8.4V15.6Q21.2 16.6 20.2 16.6H19.9Z',
    ink: SymbolInk.solid,
  );

void drawSeries(SymbolPen pen) => pen
  ..box(2.6, 3.6, 11.4, 20.4, 1.8)
  ..trace('M14.8 5.6H15Q16.6 5.6 16.6 7.2V16.8Q16.6 18.4 15 18.4H14.8')
  ..trace('M19.9 7.6Q21.4 7.6 21.4 9.1V14.9Q21.4 16.4 19.9 16.4');

const _pencil = <Corner>[
  (15.2, 5.4, 1.4),
  (19.4, 5.4, 1.4),
  (19.4, 17.4, .5),
  (17.3, 21.4, .5),
  (15.2, 17.4, .5),
];

void _writing(SymbolPen pen, SymbolInk ink, {double weight = 1}) => pen.turned(
  32,
  17.3,
  13.4,
  () => pen.shape(_pencil, ink: ink, weight: weight),
);

void drawAuthor(SymbolPen pen) {
  pen
    ..ring(9, 7.4, 3.8)
    ..trace(
      'M13.2 14.8C12 14.4 10.6 14.2 9 14.2C5 14.2 2.4 15.9 2.4 18.9Q2.4 20.6 4 20.6H11.2',
    );
  _writing(pen, SymbolInk.line);
}

void drawAuthorFilled(SymbolPen pen) {
  pen
    ..dot(9, 7.4, 4.6)
    ..trace(shoulders(2.4, 14.7, 15.8, 20.6), ink: SymbolInk.solid)
    ..trace('M13 20L19.6 10V24H13Z', ink: SymbolInk.cut);
  _writing(pen, SymbolInk.gap, weight: 2.6);
  _writing(pen, SymbolInk.solid);
}
