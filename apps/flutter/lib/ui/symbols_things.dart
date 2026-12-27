import 'symbol_pen.dart';

void drawPhone(SymbolPen pen) => pen
  ..box(6.6, 2.4, 17.4, 21.6, 3)
  ..line(10.8, 18.6, 13.2, 18.6);

void drawTablet(SymbolPen pen) => pen
  ..box(4.2, 2.8, 19.8, 21.2, 2.8)
  ..line(10.6, 18.2, 13.4, 18.2);

void drawTv(SymbolPen pen) => pen
  ..box(2.6, 4.4, 21.4, 16.8, 2.6)
  ..line(8.2, 20.2, 15.8, 20.2);

void drawTvOff(SymbolPen pen) {
  drawTv(pen);
  pen.slash();
}

void drawDevices(SymbolPen pen) => pen
  ..trace(
    'M10.6 17.4H5.4Q2.6 17.4 2.6 14.6V7Q2.6 4.2 5.4 4.2H16.2Q18.9 4.2 19 6.7',
  )
  ..box(14.2, 9.6, 21.4, 20.6, 2.2)
  ..line(6.6, 20.6, 10.6, 20.6);

void drawRemote(SymbolPen pen) => pen
  ..box(7, 2.4, 17, 21.6, 4)
  ..ring(12, 8, 2.3)
  ..dot(12, 13.4, .95)
  ..dot(12, 16.8, .95);

void drawKeyboard(SymbolPen pen) {
  pen.box(2.6, 5.4, 21.4, 18.6, 2.8);
  for (final x in const [6.6, 10.2, 13.8, 17.4]) {
    pen
      ..dot(x, 9.3, .95)
      ..dot(x, 12.2, .95);
  }
  pen.line(8.8, 15.3, 15.2, 15.3);
}

void drawServer(SymbolPen pen) => pen
  ..box(3, 3.6, 21, 11, 2.4)
  ..box(3, 13, 21, 20.4, 2.4)
  ..dot(6.9, 7.3, 1.1)
  ..dot(6.9, 16.7, 1.1)
  ..line(13.6, 7.3, 17.2, 7.3)
  ..line(13.6, 16.7, 17.2, 16.7);

const _cloud =
    'M7.2 18.6C4.6 18.6 2.6 16.7 2.6 14.3C2.6 12.2 4.1 10.6 6 10.2'
    'C6.3 7.2 8.8 5 11.8 5C14.4 5 16.6 6.6 17.4 8.9'
    'C19.7 9.1 21.4 11 21.4 13.6C21.4 16.4 19.3 18.6 16.6 18.6Z';

void drawCloud(SymbolPen pen) => pen.trace(_cloud);

void drawCloudOff(SymbolPen pen) => pen
  ..trace(_cloud)
  ..slash();

void drawCloudDone(SymbolPen pen) => pen
  ..trace(_cloud)
  ..shape(const [(8.6, 12.4, 0), (11, 14.8, .4), (15.2, 10, 0)], open: true);

void drawCloudUp(SymbolPen pen) => pen
  ..trace(
    'M7.4 17.4H7.2C4.6 17.4 2.6 15.5 2.6 13.1C2.6 11 4.1 9.4 6 9'
    'C6.3 6 8.8 3.8 11.8 3.8C14.4 3.8 16.6 5.4 17.4 7.7'
    'C19.7 7.9 21.4 9.8 21.4 12.4C21.4 15.2 19.3 17.4 16.6 17.4',
  )
  ..line(12, 20.8, 12, 12)
  ..shape(const [(8.9, 14.8, 0), (12, 11.7, .3), (15.1, 14.8, 0)], open: true);

void drawWifiOff(SymbolPen pen) => pen
  ..arc(12, 19, 14, -133, 86)
  ..arc(12, 19, 8.8, -133, 86)
  ..dot(12, 18.4, 1.9)
  ..slash();

void drawLock(SymbolPen pen) => pen
  ..box(4.8, 10.4, 19.2, 20.8, 2.8)
  ..trace('M8 10.4V7.4A4 4 0 0 1 16 7.4V10.4');

void drawLockReset(SymbolPen pen) => pen
  ..arc(12.4, 12, 8.6, -160, 318)
  ..shape(const [(2.9, 4.2, 0), (3.9, 9, .3), (8.7, 8, 0)], open: true)
  ..box(9, 11.4, 15.8, 16.2, 1.3, ink: SymbolInk.solid)
  ..trace('M10.4 11.4V9.9A2 2 0 0 1 14.4 9.9V11.4');

void drawKey(SymbolPen pen) => pen
  ..ring(7.9, 14.9, 4.7)
  ..line(11.4, 11.6, 19.9, 3.6)
  ..line(16.2, 7.1, 19, 10)
  ..dot(7, 15.8, 1.2);

const _shield =
    'M12 2.9C14 4.5 16.4 5.4 18.6 5.6Q19.8 5.8 19.8 7V11.6'
    'C19.8 16 16.8 19.4 12.6 21Q12 21.2 11.4 21C7.2 19.4 4.2 16 4.2 11.6V7'
    'Q4.2 5.8 5.4 5.6C7.6 5.4 10 4.5 12 2.9Z';

void drawShield(SymbolPen pen) => pen
  ..trace(_shield)
  ..shape(const [(8.6, 12, 0), (11.1, 14.5, .4), (15.4, 9.4, 0)], open: true);

void drawLink(SymbolPen pen) => pen
  ..trace(
    'M10.2 13.8A4.6 4.6 0 0 0 16.7 13.8L19.8 10.7A4.6 4.6 0 0 0 13.3 4.2L11.8 5.7',
  )
  ..trace(
    'M13.8 10.2A4.6 4.6 0 0 0 7.3 10.2L4.2 13.3A4.6 4.6 0 0 0 10.7 19.8L12.2 18.3',
  );

void drawLinkOff(SymbolPen pen) {
  drawLink(pen);
  pen.slash();
}

void drawBell(SymbolPen pen) => pen
  ..trace(
    'M12 3C8.4 3 6 5.7 6 9.2C6 12.7 4.9 14 4 15.3Q3 17 5 17H19'
    'Q21 17 20 15.3C19.1 14 18 12.7 18 9.2C18 5.7 15.6 3 12 3Z',
  )
  ..trace('M9.6 20C10.2 20.8 11 21.2 12 21.2S13.8 20.8 14.4 20');

void drawEye(SymbolPen pen) => pen
  ..trace(
    'M2.4 12.7Q2 12 2.4 11.3C4.5 7.8 8 5.6 12 5.6S19.5 7.8 21.6 11.3'
    'Q22 12 21.6 12.7C19.5 16.2 16 18.4 12 18.4S4.5 16.2 2.4 12.7Z',
  )
  ..ring(12, 12, 2.9);

void drawEyeOff(SymbolPen pen) {
  drawEye(pen);
  pen.slash();
}

void drawMic(SymbolPen pen) => pen
  ..box(8.7, 2.6, 15.3, 14.2, 3.3)
  ..trace('M5.2 11.2A6.8 6.8 0 0 0 18.8 11.2')
  ..line(12, 18, 12, 21.2)
  ..line(8.8, 21.2, 15.2, 21.2);

void drawMicOff(SymbolPen pen) {
  drawMic(pen);
  pen.slash();
}

void drawSpeakerOff(SymbolPen pen) => pen
  ..shape(const [
    (2.9, 9.2, 1.2),
    (6.3, 9.2, .8),
    (11.4, 4.9, .9),
    (11.4, 19.1, .9),
    (6.3, 14.8, .8),
    (2.9, 14.8, 1.2),
  ])
  ..line(15.8, 9.4, 21, 14.6)
  ..line(21, 9.4, 15.8, 14.6);

void drawCaptions(SymbolPen pen) => pen
  ..box(2.6, 4.8, 21.4, 19.2, 3)
  ..line(6.4, 11.6, 10.6, 11.6)
  ..line(13.8, 11.6, 17.6, 11.6)
  ..line(6.4, 15.3, 14.4, 15.3)
  ..dot(17.4, 15.3, .91);

void drawImage(SymbolPen pen) => pen
  ..box(2.8, 4.2, 21.2, 19.8, 3)
  ..trace('M3.2 17L7.6 12.4Q8.7 11.3 9.8 12.4L16.8 19.6')
  ..trace('M13.4 16L15.4 14Q16.4 13 17.4 14L21 17.4')
  ..dot(15.8, 9, 1.6);

void drawFilm(SymbolPen pen) => pen
  ..box(2.8, 4.2, 21.2, 19.8, 3)
  ..line(7.4, 4.4, 7.4, 19.6)
  ..line(16.6, 4.4, 16.6, 19.6)
  ..line(3, 9.4, 7.2, 9.4)
  ..line(3, 14.6, 7.2, 14.6)
  ..line(16.8, 9.4, 21, 9.4)
  ..line(16.8, 14.6, 21, 14.6);

void drawCalendar(SymbolPen pen) => pen
  ..box(3.2, 4.8, 20.8, 20.6, 3.4)
  ..line(8, 2.9, 8, 6.4)
  ..line(16, 2.9, 16, 6.4)
  ..line(3.4, 9.6, 20.6, 9.6)
  ..trace(
    'M12 18.1C10.2 16.8 8.7 15.6 8.7 14C8.7 12.9 9.5 12.1 10.5 12.1'
    'C11.1 12.1 11.7 12.4 12 13C12.3 12.4 12.9 12.1 13.5 12.1'
    'C14.5 12.1 15.3 12.9 15.3 14C15.3 15.6 13.8 16.8 12 18.1Z',
  );

const _sheet =
    'M13.2 2.8H8.2Q5.2 2.8 5.2 5.8V18.2Q5.2 21.2 8.2 21.2H15.8'
    'Q18.8 21.2 18.8 18.2V8.4Q18.8 7.6 18.2 7L14.6 3.4Q14 2.8 13.2 2.8Z';

void drawFile(SymbolPen pen) => pen
  ..trace(_sheet)
  ..line(9, 12, 15, 12)
  ..line(9, 16, 13, 16);

void drawFileUp(SymbolPen pen) => pen
  ..trace(_sheet)
  ..line(12, 17.4, 12, 10)
  ..shape(const [(9, 12.6, 0), (12, 9.6, .3), (15, 12.6, 0)], open: true);

void drawNote(SymbolPen pen) => pen
  ..trace(
    'M13 20.4H6.6Q3.6 20.4 3.6 17.4V6.6Q3.6 3.6 6.6 3.6H17.4'
    'Q20.4 3.6 20.4 6.6V13Q20.4 13.8 19.8 14.4L14.4 19.8Q13.8 20.4 13 20.4Z',
  )
  ..trace('M13.4 20V16.4Q13.4 13.4 16.4 13.4H20');

void drawCompose(SymbolPen pen) => pen
  ..trace(
    'M11.6 4.4H6.8Q3.6 4.4 3.6 7.6V17.2Q3.6 20.4 6.8 20.4H16.4Q19.6 20.4 19.6 17.2V12.4',
  )
  ..turned(
    45,
    15.2,
    8.8,
    () => pen.shape(const [
      (13.2, .6, 1.4),
      (17.2, .6, 1.4),
      (17.2, 12.8, .6),
      (15.2, 16.8, .6),
      (13.2, 12.8, .6),
    ]),
  );

void drawCards(SymbolPen pen) => pen
  ..turned(10, 13.8, 12.6, () => pen.box(9.2, 5.6, 19.2, 20.2, 2.4))
  ..trace('M6 17.4L3.6 8.6Q3 6.2 5.4 5.6L11.4 3.9');

void drawPuzzle(SymbolPen pen) => pen.trace(
  'M9.3 6.6V5.4A2.5 2.5 0 0 1 14.3 5.4V6.6H16.6Q18.9 6.6 18.9 8.9V11.1'
  'H19A2.5 2.5 0 0 1 19 16.1H18.9V18.3Q18.9 20.8 16.4 20.8H14.1V20.4'
  'A2.4 2.4 0 0 0 9.3 20.4V20.8H6.4Q3.9 20.8 3.9 18.3V16.1H4.4'
  'A2.5 2.5 0 0 0 4.4 11.1H3.9V8.9Q3.9 6.6 6.2 6.6Z',
);

void drawPlug(SymbolPen pen) => pen
  ..line(9, 2.8, 9, 7.4)
  ..line(15, 2.8, 15, 7.4)
  ..trace(
    'M6.8 7.4H17.2Q18.2 7.4 18.2 8.4V11A6.2 6.2 0 0 1 5.8 11V8.4Q5.8 7.4 6.8 7.4Z',
  )
  ..line(12, 17.2, 12, 21.2);

void drawChip(SymbolPen pen) {
  pen
    ..box(6, 6, 18, 18, 2.6)
    ..box(10, 10, 14, 14, .9);
  for (var side = 0; side < 4; side++) {
    pen.turned(side * 90, 12, 12, () {
      pen
        ..line(9.4, 2.8, 9.4, 5.6)
        ..line(14.6, 2.8, 14.6, 5.6);
    });
  }
}

void drawCode(SymbolPen pen) {
  for (final (x, y) in const [(3.4, 3.4), (13.6, 3.4), (3.4, 13.6)]) {
    pen
      ..box(x, y, x + 7, y + 7, 1.8)
      ..dot(x + 3.5, y + 3.5, 1.2);
  }
  for (final (x, y) in const [
    (14.6, 14.6),
    (19.6, 14.6),
    (17.1, 17.1),
    (14.6, 19.6),
    (19.6, 19.6),
  ]) {
    pen.dot(x, y, 1.25);
  }
}

void drawHourglass(SymbolPen pen) => pen
  ..line(5.4, 3, 18.6, 3)
  ..line(5.4, 21, 18.6, 21)
  ..trace(
    'M7.2 3V6.4C7.2 9 10.6 10.2 10.6 12S7.2 15 7.2 17.6V21'
    'M16.8 3V6.4C16.8 9 13.4 10.2 13.4 12S16.8 15 16.8 17.6V21',
  );

void drawIdea(SymbolPen pen) => pen
  ..trace(
    'M9.2 17.2C9.2 15.6 8.5 14.8 7.6 13.8C6.5 12.6 5.8 11.1 5.8 9.4'
    'A6.2 6.2 0 0 1 18.2 9.4C18.2 11.1 17.5 12.6 16.4 13.8'
    'C15.5 14.8 14.8 15.6 14.8 17.2Z',
  )
  ..line(10, 20.8, 14, 20.8);

void drawLearn(SymbolPen pen) => pen
  ..trace(
    'M11.1 4.6Q12 4.2 12.9 4.6L21 8.6Q22 9.2 21 9.8L12.9 13.8'
    'Q12 14.2 11.1 13.8L3 9.8Q2 9.2 3 8.6Z',
  )
  ..trace('M6.2 11.8V16.2C7.6 18 9.6 19 12 19S16.4 18 17.8 16.2V11.8')
  ..line(21.2, 9.6, 21.2, 15.4);

void drawTrend(SymbolPen pen) => pen
  ..shape(const [
    (2.9, 17, 0),
    (8.6, 11.2, .6),
    (12.8, 15.2, .6),
    (20.8, 7, 0),
  ], open: true)
  ..shape(const [(15.4, 6.8, 0), (21, 6.8, .4), (21, 12.4, 0)], open: true);
