import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/live/field.dart';
import 'package:wordperch_playground/reader/live/fold.dart';
import 'package:wordperch_playground/reader/live/panel_plan.dart';
import 'package:wordperch_playground/reader/live/seats.dart';

import 'support/phone_tour.dart';

const _english = ['Unmute', 'Voice', 'Type', 'Captions', 'End'];
const _spanish = ['Silenciar', 'Voz', 'Escribir', 'Subtítulos', 'Finalizar'];
const _whole = Rect.fromLTRB(8, 600, 385, 800);
const _corner = Rect.fromLTWH(319, 734, 52, 52);
const _centre = Rect.fromLTWH(111, 240, 171, 171);
const _spots = [
  Rect.fromLTWH(22, 622, 66, 84),
  Rect.fromLTWH(300, 622, 66, 84),
  Rect.fromLTWH(30, 734, 240, 52),
];

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  for (final (name, orb) in [('corner', _corner), ('centre', _centre)]) {
    test('the controls stay inside their glass all the way to a $name orb', () {
      for (var i = 1; i <= 100; i++) {
        final fold = PanelFold(_whole, orb, i / 100, still: false);
        final glass = fold.shape.outerRect.inflate(.01);
        for (final spot in _spots) {
          final (:at, :scale) = fold.place(spot.topLeft);
          final drawn = at & spot.size * scale;
          expect(glass.contains(drawn.topLeft), isTrue, reason: '$i $spot');
          expect(glass.contains(drawn.bottomRight), isTrue, reason: '$i $spot');
        }
      }
    });
  }

  test('the glass is gone before it settles behind the orb', () {
    expect(PanelFold.seen.transform(1), 1);
    expect(PanelFold.seen.transform(.06), 0);
    expect(PanelFold.seen.transform(.002), 0);
    var last = 0.0;
    for (var i = 0; i <= 100; i++) {
      final now = PanelFold.seen.transform(i / 100);
      expect(now, greaterThanOrEqualTo(last));
      last = now;
    }
  });

  test('folded controls take no room', () {
    const folded = PanelFold(_whole, _corner, 0, still: false);
    expect(folded.shape, RRect.zero);
  });

  test('with reduced motion the controls never move', () {
    for (final t in [.1, .5, 1.0]) {
      final fold = PanelFold(_whole, _corner, t, still: true);
      expect(fold.shape.outerRect, _whole);
      expect(fold.place(_spots.first.topLeft).at, _spots.first.topLeft);
      expect(fold.place(_spots.first.topLeft).scale, 1);
    }
  });

  test('the orb sits inside the typed line and leaves the whole width', () {
    const line = Rect.fromLTRB(LiveField.side, 746, 377, 800);
    final orb = LiveField.orb(line.left, line.bottom);
    expect(line.contains(orb.topLeft), isTrue);
    expect(line.contains(orb.bottomRight), isTrue);
    expect(orb.center.dy, line.center.dy);
  });

  for (final (page, safe) in [
    (const Size(874, 402), const EdgeInsets.fromLTRB(62, 0, 62, 21)),
    (const Size(852, 393), EdgeInsets.zero),
    (const Size(667, 375), EdgeInsets.zero),
  ]) {
    for (final (large, labels) in [
      (1.0, _english),
      (1.3, _english),
      (1.0, _spanish),
      (1.3, _spanish),
    ]) {
      test(
        'sideways at $page and $large, orb, words and controls are apart',
        () {
          final seats = LiveSeats(page, safe);
          final plan = PanelPlan(
            PanelNeeds(
              seats: seats,
              orb: seats.orb,
              labels: labels,
              said: 'Listening',
              label: const TextStyle(
                fontFamily: 'Inter',
                fontSize: 14,
                height: 1.2,
              ),
              headline: const TextStyle(
                fontFamily: 'Inter',
                fontSize: 19,
                height: 1.2,
              ),
              detail: 22 + 22 * large,
              scaler: TextScaler.linear(large),
            ),
          );
          final inside = safe.deflateRect(Offset.zero & page);
          expect(seats.sideways, isTrue);
          expect(plan.whole.overlaps(seats.orb), isFalse);
          expect(plan.whole.overlaps(seats.words), isFalse);
          expect(seats.words.overlaps(seats.orb), isFalse);
          expect(seats.words.width, greaterThan(220));
          for (final part in [plan.whole, seats.orb, seats.corner(21)]) {
            expect(inside.expandToInclude(part), inside, reason: '$part');
          }
        },
      );
    }
  }

  test(
    'an upright phone keeps its orb, words and controls where they were',
    () {
      const seats = LiveSeats(Size(402, 874), EdgeInsets.only(bottom: 34));
      expect(seats.sideways, isFalse);
      expect(seats.orb.center, const Offset(201, 874 * .38));
      expect(seats.words.left, 24);
      expect(seats.words.top, seats.orb.bottom + 34);
      expect(seats.panel, 386);
      expect(seats.lineSide(16), 16);
    },
  );
}
