import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/ui/tones.dart';

class _Session extends Fake implements LibrarySession {
  _Session(this.pictures);
  final Map<String, MemoryImage> pictures;

  final asked = <String>[];

  @override
  Future<MemoryImage?> cover(String id, int pixels) async {
    asked.add(id);
    return pictures[id];
  }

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

Future<void> _show(WidgetTester tester, Widget child) => tester.pumpWidget(
  MaterialApp(
    home: MediaQuery(
      data: const MediaQueryData(size: Size(402, 874)),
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

void main() {
  testWidgets('a square cover stays square', (tester) async {
    final art = await tester.runAsync(() => _picture(300, 300));
    final session = _Session({'a': art!});
    await _show(
      tester,
      SeatedCover(session, const CoverRef(id: 'a', title: 'Square'), 100),
    );
    await _load(tester);
    final size = tester.getSize(find.byType(CoverImage));
    expect(size.width, closeTo(size.height, .5));
    expect(find.byType(PlainCover), findsNothing);
  });

  testWidgets('a book without a cover gets a drawn one', (tester) async {
    await _show(
      tester,
      SeatedCover(
        _Session({}),
        const CoverRef(id: 'a', title: 'The River Gate', author: 'Mae Linden'),
        150,
      ),
    );
    await _load(tester);
    expect(find.byType(PlainCover), findsOneWidget);
    expect(tester.getSize(find.byType(CoverImage)), const Size(100, 150));
  });

  testWidgets('a cover the server replaces is never asked for', (tester) async {
    final session = _Session({});
    await _show(
      tester,
      SeatedCover(
        session,
        const CoverRef(id: 'a', title: 'The River Gate', drawn: true),
        150,
      ),
    );
    await tester.pump();
    expect(find.byType(PlainCover), findsOneWidget);
    expect(session.asked, isEmpty);
  });

  testWidgets('a stack keeps its width when there is one book', (tester) async {
    await _show(
      tester,
      CoverPile(_Session({}), const [CoverRef(id: 'a', title: 'One')], 150),
    );
    await _load(tester);
    expect(tester.getSize(find.byType(CoverPile)), const Size(100, 150));
  });

  test('an older server names one cover and a newer one three', () {
    Json author(Json more) => {'id': '3', 'name': 'Mae Linden', ...more};
    final old = CollectionRef.author(
      wire.Author.fromJson(author({'cover': 'a'})),
    );
    expect(old.covers.single.id, 'a');
    expect(old.covers.single.named, isFalse);
    final now = CollectionRef.author(
      wire.Author.fromJson(
        author({
          'cover': 'a',
          'letter': 'L',
          'covers': [
            {
              'id': 'b',
              'title': 'B',
              'status': 'reading',
              'progressPercent': 4,
            },
            {'id': 'a', 'title': 'A', 'status': 'unread'},
          ],
        }),
      ),
    );
    expect([for (final cover in now.covers) cover.id], ['b', 'a']);
    expect(now.covers.first.percent, 4);
    expect(now.letter, 'L');
    expect(
      CollectionRef.author(wire.Author.fromJson(author({}))).covers,
      isEmpty,
    );
  });
}
