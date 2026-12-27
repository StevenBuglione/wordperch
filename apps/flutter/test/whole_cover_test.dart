import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/cover_shape.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/reader/held_shape.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/player_seat.dart';
import 'package:wordperch_playground/reader/portrait_dock.dart';
import 'package:wordperch_playground/ui/cover_lift.dart';
import 'package:wordperch_playground/ui/tones.dart';

class _Session extends Fake implements LibrarySession {
  _Session(this.picture);
  final MemoryImage picture;

  @override
  Future<MemoryImage?> cover(String id, int pixels) async => picture;
  @override
  ResizeImage? lastCover(String id) => null;
  @override
  bool coverless(String id) => false;
  @override
  void rememberCover(String id, ResizeImage image) {}
}

Future<MemoryImage> _picture(int width, int height) async {
  final record = ui.PictureRecorder();
  Canvas(record).drawColor(const Color(0xff2255aa), BlendMode.src);
  final image = await record.endRecording().toImage(width, height);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  return MemoryImage(Uint8List.view(bytes!.buffer));
}

Future<void> _show(
  WidgetTester tester,
  Widget child, {
  Size screen = const Size(402, 874),
}) => tester.pumpWidget(
  MaterialApp(
    home: MediaQuery(
      data: MediaQueryData(size: screen),
      child: ToneScope(Tones.phoneDark, child: Center(child: child)),
    ),
  ),
);

Future<void> _load(WidgetTester tester) async {
  for (var i = 0; i < 6; i++) {
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 30)),
    );
    await tester.pump(const Duration(milliseconds: 300));
  }
}

final _book = CatalogBook.fromJson(const {
  'id': 'a',
  'title': 'The River Gate',
  'library': '',
});

void main() {
  for (final (width, height, shown, fit) in [
    (400, 600, 2 / 3, BoxFit.cover),
    (372, 600, .62, BoxFit.cover),
    (480, 600, .8, BoxFit.cover),
    (600, 600, .85, BoxFit.contain),
    (270, 600, .6, BoxFit.contain),
  ]) {
    testWidgets('a $width by $height cover is whole on every big page', (
      tester,
    ) async {
      final art = await tester.runAsync(() => _picture(width, height));
      for (final cover in [
        BookCover(
          _Session(art!),
          _book,
          300,
          lifted: true,
          cut: CoverCut.whole,
        ),
        SeatedCover(_Session(art), CoverRef.of(_book), 300, framed: true),
      ]) {
        await _show(tester, cover);
        final before = tester.getSize(find.byWidget(cover));
        expect(before.height, 300);
        expect(before.aspectRatio, closeTo(CoverShape.unknown, .001));
        await _load(tester);
        final size = tester.getSize(find.byWidget(cover));
        expect(size.height, 300);
        expect(size.aspectRatio, closeTo(shown, .005));
        final image = tester.widget<CoverImage>(find.byType(CoverImage));
        expect(image.fit, fit);
      }
    });
  }

  for (final (name, width, height) in [
    ('ordinary', 400, 600),
    ('tall', 270, 600),
    ('square', 600, 600),
    ('wide', 780, 600),
  ]) {
    testWidgets('the $name cover keeps its own shape on the remote', (
      tester,
    ) async {
      final art = await tester.runAsync(() => _picture(width, height));
      for (final screen in const [Size(402, 874), Size(874, 402)]) {
        for (final most in [CoverShape.seat, CoverShape.widest, 1.3]) {
          final cover = BookCover(
            _Session(art!),
            _book,
            200,
            lifted: true,
            cut: CoverCut.own,
            most: most,
          );
          await _show(tester, cover, screen: screen);
          await _load(tester);
          final size = tester.getSize(find.byWidget(cover));
          expect(size.aspectRatio, closeTo(width / height, .01));
          expect(size.height, lessThanOrEqualTo(200.1));
          expect(size.width, lessThanOrEqualTo(200 * most + .1));
          final image = tester.widget<CoverImage>(find.byType(CoverImage));
          expect(image.fit, BoxFit.cover);
        }
      }
    });
  }

  testWidgets('the lifted copy has the shape of the cover', (tester) async {
    final art = await tester.runAsync(() => _picture(372, 600));
    await _show(
      tester,
      CoverLift(BookCover(_Session(art!), _book, 300, cut: CoverCut.whole)),
    );
    await _load(tester);
    expect(
      tester.getSize(find.byType(CoverLift)).aspectRatio,
      closeTo(.62, .005),
    );
  });

  testWidgets('a tablet shows the whole cover too', (tester) async {
    final art = await tester.runAsync(() => _picture(372, 600));
    await _show(
      tester,
      BookCover(_Session(art!), _book, 300, lifted: true, cut: CoverCut.whole),
      screen: const Size(1194, 834),
    );
    await _load(tester);
    expect(
      tester.getSize(find.byType(BookCover)).aspectRatio,
      closeTo(.62, .005),
    );
  });

  test('the held cover keeps one shape from the bar to the card', () {
    const card = Rect.fromLTWH(10, 300, 382, 360);
    const dock = Rect.fromLTWH(21, 700, 360, PortraitDock.height);
    for (final shape in [.62, 2 / 3, .8]) {
      for (final rtl in [false, true]) {
        for (final open in [0.0, .3, .7, 1.0]) {
          final place = HeldShape.jacket(
            dock,
            card,
            open,
            13,
            rtl: rtl,
            seat: PlayerSeat(shape, heard: false),
          );
          expect(place.width / place.height, closeTo(shape, .001));
        }
      }
    }
    expect(
      HeldShape.jacket(
        dock,
        card,
        1,
        13,
        rtl: false,
        seat: const PlayerSeat(.675, heard: false),
      ).size,
      within(distance: .1, from: HeldCardSize.jacket.size),
    );
  });
}
