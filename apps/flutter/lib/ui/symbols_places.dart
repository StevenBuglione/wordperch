import 'dart:math' as math;

import 'symbol_pen.dart';
import 'symbols_reading.dart' show notebook;

const _house = <Corner>[
  (12, 2.9, 1.8),
  (20.4, 10, 1.6),
  (20.4, 20.6, 2.6),
  (3.6, 20.6, 2.6),
  (3.6, 10, 1.6),
];

void drawHome(SymbolPen pen) => pen
  ..shape(_house)
  ..trace('M9.2 20.6V15.6Q9.2 14 10.8 14H13.2Q14.8 14 14.8 15.6V20.6');

void drawHomeFilled(SymbolPen pen) => pen
  ..shape(_house, ink: SymbolInk.solid)
  ..trace(
    'M9.4 21.6V15.8Q9.4 14.4 10.8 14.4H13.2Q14.6 14.4 14.6 15.8V21.6Z',
    ink: SymbolInk.cut,
  );

void drawLibrary(SymbolPen pen) => pen
  ..box(2.6, 3.6, 7.1, 20.4, 1.2)
  ..box(7.1, 3.6, 11.6, 20.4, 1.2)
  ..turned(-14, 17.6, 12, () => pen.box(15.4, 4, 19.8, 20, 1.2));

void drawLibraryFilled(SymbolPen pen) => pen
  ..box(2.6, 3.6, 4.8, 20.4, .8, ink: SymbolInk.solid)
  ..box(8.5, 3.6, 10.9, 20.4, .8, ink: SymbolInk.solid)
  ..turned(
    -14,
    17.6,
    12,
    () => pen.box(16.4, 3.9, 18.8, 20.1, .8, ink: SymbolInk.solid),
  );

const _nearBubble =
    'M9.4 3.4C13.4 3.4 16.4 6 16.4 9.4C16.4 12.8 13.4 15.4 9.4 15.4'
    'C8.7 15.4 8 15.3 7.4 15.2C6.3 16 5 16.5 3.7 16.6'
    'C3.2 16.6 3 16.2 3.3 15.8C3.8 15.1 4.1 14.4 4.2 13.6'
    'C3 12.5 2.4 11 2.4 9.4C2.4 6 5.4 3.4 9.4 3.4Z';

void drawChats(SymbolPen pen) => pen
  ..trace(_nearBubble)
  ..trace(
    'M19 9.9C20.7 11 21.7 12.6 21.7 14.5C21.7 16 21.1 17.4 20 18.5'
    'C20.1 19.2 20.4 19.9 20.8 20.5C21.1 20.9 20.9 21.3 20.4 21.3'
    'C19.1 21.2 17.9 20.8 16.8 20.1C16.2 20.2 15.6 20.3 14.9 20.3'
    'C13.1 20.3 11.5 19.8 10.3 18.9',
  );

void drawChatsFilled(SymbolPen pen) => pen
  ..trace(
    'M14.9 8.6C18.8 8.6 21.7 11.2 21.7 14.5C21.7 16 21.1 17.4 20 18.5'
    'C20.1 19.2 20.4 19.9 20.8 20.5C21.1 20.9 20.9 21.3 20.4 21.3'
    'C19.1 21.2 17.9 20.8 16.8 20.1C16.2 20.2 15.6 20.3 14.9 20.3'
    'C11.1 20.3 8.2 17.8 8.2 14.5C8.2 11.2 11.1 8.6 14.9 8.6Z',
    ink: SymbolInk.solid,
  )
  ..add(decodeVector([_nearBubble]), ink: SymbolInk.gap, weight: 2.7)
  ..trace(_nearBubble, ink: SymbolInk.solid);

void drawNotebookFilled(SymbolPen pen) => pen
  ..shape(notebook, ink: SymbolInk.solid)
  ..add(decodeVector(['M8.9 1.5V22.5']), ink: SymbolInk.gap, weight: .9);

void drawSettings(SymbolPen pen) => pen
  ..shape(_gear)
  ..ring(12, 12, 3.1);

void drawSettingsFilled(SymbolPen pen) => pen
  ..shape(_gear, ink: SymbolInk.solid)
  ..trace(
    'M8.7 12a3.3 3.3 0 1 0 6.6 0a3.3 3.3 0 1 0-6.6 0Z',
    ink: SymbolInk.cut,
  );

final _gear = <Corner>[
  for (var tooth = 0; tooth < 8; tooth++)
    for (final (turn, reach, radius) in const [
      (-14.5, 7.1, .8),
      (-9.5, 9.4, 1.0),
      (9.5, 9.4, 1.0),
      (14.5, 7.1, .8),
    ])
      (
        12 + reach * math.sin((tooth * 45 + turn) * math.pi / 180),
        12 - reach * math.cos((tooth * 45 + turn) * math.pi / 180),
        radius,
      ),
];

String shoulders(double left, double top, double right, double bottom) {
  final mid = (left + right) / 2, wide = (right - left) / 2;
  final a = top + (bottom - top) * .73, bend = wide * .57;
  return 'M$left $a C$left ${top + 1.6} ${mid - bend} $top $mid $top '
      'S$right ${top + 1.6} $right $a Q$right $bottom ${right - 1.6} $bottom '
      'H${left + 1.6} Q$left $bottom $left $a Z';
}

void drawPerson(SymbolPen pen) => pen
  ..ring(12, 7.6, 4)
  ..trace(shoulders(4.4, 14.5, 19.6, 20.8));

void drawPersonFilled(SymbolPen pen) => pen
  ..dot(12, 7.6, 4.9)
  ..trace(shoulders(4.4, 14.9, 19.6, 20.8), ink: SymbolInk.solid);

void drawPeople(SymbolPen pen) => pen
  ..ring(8.7, 8.4, 3.5)
  ..trace(shoulders(2.2, 14.8, 15.2, 20.2))
  ..trace('M14.9 5.2A3.5 3.5 0 0 1 14.9 11.6')
  ..trace('M17.4 14.9C20 15.2 21.8 16.6 21.8 18.6Q21.8 20.2 20.2 20.2H18.8');

void _personBeside(SymbolPen pen) => pen
  ..ring(9.4, 7.8, 3.8)
  ..trace(shoulders(2.4, 14.5, 16.4, 20.6));

void drawPersonAdd(SymbolPen pen) {
  _personBeside(pen);
  pen
    ..line(19.2, 6.8, 19.2, 12.4)
    ..line(16.4, 9.6, 22, 9.6);
}

void drawPersonRemove(SymbolPen pen) {
  _personBeside(pen);
  pen.line(16.4, 9.6, 22, 9.6);
}

const _folder =
    'M2.9 8V6.9Q2.9 4.4 5.4 4.4H8.3Q9.3 4.4 10 5.1L11 6.1Q11.7 6.8 12.7 6.8'
    'H18.4Q21.1 6.8 21.1 9.5V16.8Q21.1 19.6 18.3 19.6H5.7'
    'Q2.9 19.6 2.9 16.8Z';

void drawFolder(SymbolPen pen) => pen
  ..trace(_folder)
  ..line(2.9, 10.6, 21.1, 10.6);

void drawFolderIn(SymbolPen pen) => pen
  ..trace(_folder)
  ..line(7.9, 13.2, 16.1, 13.2)
  ..trace('M13.2 10.3L16.1 13.2L13.2 16.1');

void drawFolderOut(SymbolPen pen) => pen
  ..trace(_folder)
  ..line(7.9, 13.2, 16.1, 13.2)
  ..trace('M10.8 10.3L7.9 13.2L10.8 16.1');

void drawInbox(SymbolPen pen) => pen
  ..trace(
    'M2.9 13.4L5.3 6.3Q6 4.4 8 4.4H16Q18 4.4 18.7 6.3L21.1 13.4V16.8'
    'Q21.1 19.6 18.3 19.6H5.7Q2.9 19.6 2.9 16.8Z',
  )
  ..trace(
    'M2.9 13.4H7.6Q8.5 13.4 8.9 14.2Q9.6 15.8 11 15.8H13'
    'Q14.4 15.8 15.1 14.2Q15.5 13.4 16.4 13.4H21.1',
  );

void drawMail(SymbolPen pen) => pen
  ..box(2.8, 5, 21.2, 19, 2.8)
  ..trace('M3.6 7L10.4 12.6Q12 13.8 13.6 12.6L20.4 7');

void drawMailOpen(SymbolPen pen) => pen
  ..trace(
    'M2.9 10.4Q2.9 9.2 3.9 8.5L10.6 3.8Q12 2.9 13.4 3.8L20.1 8.5'
    'Q21.1 9.2 21.1 10.4V17.8Q21.1 20.6 18.3 20.6H5.7Q2.9 20.6 2.9 17.8Z',
  )
  ..trace('M3.4 9.6L10.4 14.4Q12 15.4 13.6 14.4L20.6 9.6');

void drawGlobe(SymbolPen pen) => pen
  ..ring(12, 12, 8.3)
  ..trace('M12 3.2C14.6 5.5 15.9 8.6 15.9 12S14.6 18.5 12 20.8')
  ..trace('M12 3.2C9.4 5.5 8.1 8.6 8.1 12S9.4 18.5 12 20.8')
  ..line(3.2, 12, 20.8, 12);

void drawPin(SymbolPen pen) => _pushPin(pen, SymbolInk.line);
void drawPinFilled(SymbolPen pen) => _pushPin(pen, SymbolInk.solid);

void _pushPin(SymbolPen pen, SymbolInk ink) => pen
  ..trace(
    'M8.4 3.2H15.6Q16.8 3.2 16.6 4.4L15.8 9.6C17.6 10.5 18.7 12 18.9 13.7'
    'Q19 14.8 17.9 14.8H6.1Q5 14.8 5.1 13.7C5.3 12 6.4 10.5 8.2 9.6'
    'L7.4 4.4Q7.2 3.2 8.4 3.2Z',
    ink: ink,
  )
  ..line(12, 14.8, 12, 21);

void drawFlag(SymbolPen pen) => pen
  ..line(5.4, 3.4, 5.4, 20.8)
  ..trace(
    'M5.4 4.6C9.6 2.8 12.4 6.6 18.2 5.1Q19.2 4.9 19.2 5.9V13.1'
    'Q19.2 13.8 18.5 14C12.6 15.6 9.6 11.9 5.4 13.9',
  );

void drawPlace(SymbolPen pen) => pen
  ..trace(
    'M12 21C11.5 21 11.1 20.8 10.7 20.4C7.6 17.3 5 13.8 5 10.1'
    'A7 7 0 0 1 19 10.1C19 13.8 16.4 17.3 13.3 20.4C12.9 20.8 12.5 21 12 21Z',
  )
  ..ring(12, 10.1, 2.5);

void drawTag(SymbolPen pen) => pen
  ..line(9.4, 3.8, 7.4, 20.2)
  ..line(16.6, 3.8, 14.6, 20.2)
  ..line(4.4, 8.8, 20.6, 8.8)
  ..line(3.4, 15.2, 19.6, 15.2);
