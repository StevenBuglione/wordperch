import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/chat_shelf.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/chats/cover.dart';
import 'package:wordperch_playground/reader/composer/chips.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/notebook/page_cover.dart';
import 'package:wordperch_playground/reader/shelf_cover.dart';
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

final _book = CatalogBook.fromJson(const {
  'id': 'a',
  'title': 'The River Gate',
  'library': '',
});

const ChatVolume _volume = (id: 'a', title: 'The River Gate');

Map<String, Widget> _covers(LibrarySession session) => {
  'a row': BookCover(session, _book, 88),
  'a lifted row': BookCover(session, _book, 78, lifted: true),
  'a search row': BookCover(session, _book, 60),
  'a shelf': ShelfCover(session, _book, 150, linked: false, progress: true),
  'a volume': VolumeCover(session, _book, 150, '2', selected: false),
  'a front row': SeatedCover(session, CoverRef.of(_book), 128),
  'a front grid': SeatedCover(session, CoverRef.of(_book), 168, widest: 112),
  'a front list': SeatedCover(session, CoverRef.of(_book), 46, widest: 32),
  'a chat': ChatCover(session, _volume, 44),
  'a chat room': ChatCover(session, _volume, 120),
  'chats': CoverFan(session, const [_volume, _volume, _volume], 60),
  'a note': NoteCover(
    session,
    NoteFacts(const {'id': 'n', 'bookId': 'a', 'bookTitle': 'The River Gate'}),
    48,
  ),
  'a chip': CoverThumb(session, 'a', 36),
  'the Notebook': PageCover(session, 'a', _book.title, 208),
  'a journal': PageCover(session, 'a', _book.title, 104),
  'a page’s passage': PageCover(session, 'a', _book.title, 28, radius: 4),
};

void main() {
  Iterable<RenderImage> images(WidgetTester tester) =>
      tester.renderObjectList<RenderImage>(find.byType(RawImage));

  Future<void> show(WidgetTester tester, Widget cover, Size screen) async {
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(size: screen),
          child: ToneScope(
            Tones.phoneDark,
            child: Center(
              child: KeyedSubtree(key: const ValueKey('cover'), child: cover),
            ),
          ),
        ),
      ),
    );
    for (var i = 0; i < 4 || (i < 200 && images(tester).isEmpty); i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await tester.pump(const Duration(milliseconds: 300));
    }
  }

  double visible(RenderImage drawn) {
    final whole = Size(
      drawn.image!.width.toDouble(),
      drawn.image!.height.toDouble(),
    );
    final seen = applyBoxFit(drawn.fit!, whole, drawn.size).source;
    return seen.width * seen.height / (whole.width * whole.height);
  }

  for (final shape in [.5, .55, .6, .62, 2 / 3, .703, .75, .85, 1.0]) {
    testWidgets('a cover of $shape is never cut in a row or grid', (
      tester,
    ) async {
      final width = (shape * 600).round();
      final art = await tester.runAsync(() => _picture(width, 600));
      for (final MapEntry(key: place, value: cover) in _covers(
        _Session(art!),
      ).entries) {
        await tester.pumpWidget(const SizedBox());
        await show(tester, cover, const Size(402, 874));
        expect(images(tester), isNotEmpty, reason: place);
        for (final drawn in images(tester)) {
          expect(visible(drawn), greaterThan(.975), reason: place);
          expect(
            drawn.size.aspectRatio,
            closeTo(shape, .025),
            reason: '$place ${drawn.size}',
          );
        }
      }
    });
  }

  testWidgets('a row keeps its place whatever the cover', (tester) async {
    final rooms = <Size>{};
    for (final width in [300, 400, 600]) {
      final art = await tester.runAsync(() => _picture(width, 600));
      await tester.pumpWidget(const SizedBox());
      await show(
        tester,
        BookCover(_Session(art!), _book, 88),
        const Size(402, 874),
      );
      rooms.add(tester.getSize(find.byKey(const ValueKey('cover'))));
    }
    expect(rooms, hasLength(1));
  });

  testWidgets('a tablet shows the whole cover too', (tester) async {
    final art = await tester.runAsync(() => _picture(600, 600));
    await show(
      tester,
      BookCover(_Session(art!), _book, 88),
      const Size(1194, 834),
    );
    expect(images(tester).single.size.aspectRatio, closeTo(1, .001));
  });
}
