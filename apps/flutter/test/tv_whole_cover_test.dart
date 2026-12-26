import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/reader/tv/side.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'support/tv_sofa.dart';

Future<Uint8List> _picture(int width, int height) async {
  final record = ui.PictureRecorder();
  ui.Canvas(record).drawColor(const Color(0xff336699), BlendMode.src);
  final image = await record.endRecording().toImage(width, height);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  return bytes!.buffer.asUint8List();
}

void main() {
  for (final (name, width, height) in [
    ('an ordinary', 400, 600),
    ('a tall', 330, 600),
    ('a square', 600, 600),
    ('a wide', 780, 600),
  ]) {
    testWidgets('$name cover is whole in Focus and in Listen', (tester) async {
      final picture = (await tester.runAsync(() => _picture(width, height)))!;
      http.Response? cover(http.BaseRequest request) =>
          request.url.path.contains('cover')
          ? http.Response.bytes(
              picture,
              200,
              headers: {'content-type': 'image/png'},
            )
          : null;

      await TvSofa.run(tester, (sofa) async {
        await sofa.open();
        Future<void> whole(Type place, Size room) async {
          for (var i = 0; i < 6; i++) {
            await tester.runAsync(
              () => Future<void>.delayed(const Duration(milliseconds: 20)),
            );
            await sofa.tour.settle(4);
          }
          Finder within(Type part) => find.descendant(
            of: find.descendant(
              of: find.byType(place),
              matching: find.byType(BookCover),
            ),
            matching: find.byType(part),
          );
          final size = tester.getSize(within(CoverImage));
          expect(size.aspectRatio, closeTo(width / height, .003));
          expect(size.width, lessThanOrEqualTo(room.width + .1));
          expect(size.height, lessThanOrEqualTo(room.height + .1));
          expect(
            size.width > room.width - 1 || size.height > room.height - 1,
            isTrue,
          );
          expect(tester.getSize(within(CoverStanding)), size);
        }

        sofa.controls.setMode(ReadingWay.focus);
        await whole(PauseView, const Size(560 * .704, 560));
        sofa.controls.setMode(ReadingWay.listen);
        await whole(TvSide, const Size(394, 590));
      }, replies: {'*': cover});
    });
  }
}
