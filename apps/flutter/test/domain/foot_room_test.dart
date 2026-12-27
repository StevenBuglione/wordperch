import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/portrait_dock.dart';

void main() {
  const phone = Size(412, 915);

  for (final (strip, foot, middle) in [
    (34.0, 30.0, 41.0),
    (24.0, 30.0, 41.0),
  ]) {
    test('the row at the foot keeps its place over a strip of $strip', () {
      final room = CornerRoom(phone, EdgeInsets.only(top: 59, bottom: strip));
      expect(phone.height - room.view.bottom, foot);
      expect(phone.height - room.more.bottom, foot);
      expect(phone.height - room.bottomMiddle, middle);
      expect(PortraitDock.floor(strip), 21);
    });
  }

  test('the row at the foot stands above three buttons', () {
    const room = CornerRoom(phone, EdgeInsets.only(top: 24, bottom: 48));
    expect(phone.height - room.view.bottom, 56);
    expect(phone.height - room.more.bottom, 56);
    expect(room.bottomMiddle, room.view.center.dy);
    expect(PortraitDock.floor(48), 56);
  });
}
