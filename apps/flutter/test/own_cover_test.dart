import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/queue.dart';
import 'package:wordperch_playground/data/adding/shown.dart';
import 'package:wordperch_playground/reader/adding/cover_choice.dart';
import 'package:wordperch_playground/reader/adding/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'support/adding_door.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';
import 'support/picture_picker.dart';

const _file = {'kind': 'file'};
const _kavita = {'kind': 'library', 'name': 'Kavita'};

Future<Uint8List> _drawn(int width, int height, Color color) async {
  final recorder = ui.PictureRecorder();
  Canvas(recorder).drawColor(color, BlendMode.src);
  final image = await recorder.endRecording().toImage(width, height);
  final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  return bytes!.buffer.asUint8List();
}

class _CoverServer {
  _CoverServer({
    this.found = _file,
    this.version,
    this.you = true,
    this.editable = true,
  });
  final Map<String, Object?> found;
  final bool you, editable;
  final front = FrontServer(FrontServer.shelf(6));
  final said = <String>[];
  String? version;
  bool drawn = false;
  int? refuse;
  late Uint8List earlier;
  Uint8List? own;

  http.Response _json(Object value, [int status = 200]) => http.Response(
    jsonEncode(value),
    status,
    headers: {'content-type': 'application/json'},
  );

  Map<String, Object?> get _own => {
    'version': ?version,
    if (drawn) 'drawn': true,
    if ((version != null || drawn) && you) 'you': true,
    'editable': editable,
    'found': found,
  };

  http.Response? call(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    if (path == 'books/3/drawn-cover') {
      said.add('DRAWN');
      own = version = null;
      drawn = true;
      return _json(_own);
    }
    if (path == 'books/3/own-cover') {
      said.add(request.method);
      if (refuse case final status?) {
        return _json({'code': 'invalid_cover'}, status);
      }
      if (request.method == 'PUT') {
        own = (request as http.Request).bodyBytes;
        version = 'v${said.length}';
      } else {
        own = version = null;
      }
      drawn = false;
      return _json(_own);
    }
    if (path == 'books/3/cover') {
      final under = request.url.queryParameters['of'] == 'found';
      return http.Response.bytes(under ? earlier : own ?? earlier, 200);
    }
    if (path == 'books/3/detail') {
      return _json({
        'book': {...front.books[2], 'coverPath': 'books/3/cover'},
        'canRead': true,
        'sections': <Object>[],
        'contents': <Object>[],
        'enrichments': <Object>[],
        'notes': <Object>[],
        'shared': false,
        'ownCover': _own,
      });
    }
    return front.call(request);
  }
}

Future<void> _visit(
  WidgetTester tester,
  _CoverServer server,
  Future<void> Function(_Page page) body, {
  double textScale = 1,
  String appearance = 'DARK',
}) async {
  late Uint8List chosen;
  await tester.runAsync(() async {
    server.earlier = await _drawn(200, 300, Colors.indigo);
    chosen = await _drawn(300, 400, Colors.orange);
  });
  final picker = PicturePicker(chosen);
  FilePicker.platform = picker;
  await PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    textScale: textScale,
    appearance: appearance,
    replies: {'*': server.call},
    (tour) async {
      final files = PaperFiles()..next = [PaperFile('tide.epub')];
      final session = tour.session;
      final queue = AddingQueue(
        AddingStandIn(
          landings: const {'tide.epub': Landing(id: '3', title: 'Tide 3')},
        ),
        files,
        ShownArrivals(null, 'ada'),
        arrived: session.refresh,
      );
      session.takeBooks(queue);
      await tour.settle();
      await tour.tap('Library');
      await tour.tap('Add books');
      await tester.pump(const Duration(seconds: 2));
      await tour.settle();
      await tour.tap('More');
      await tester.tap(find.text('Book details'));
      await _real(tour);
      expect(find.byType(BookDetailsPage), findsOneWidget);
      await body(_Page(tour, session, picker));
    },
  );
}

Future<void> _real(PhoneTour tour, [int rounds = 6]) async {
  for (var i = 0; i < rounds; i++) {
    await tour.tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 20)),
    );
    await tour.settle(3);
  }
}

class _Page {
  _Page(this.tour, this.session, this.picker);
  final PhoneTour tour;
  final LibrarySession session;
  final PicturePicker picker;

  Future<void> press(String name, [int rounds = 6]) async {
    await tour.tap(name);
    await _real(tour, rounds);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a picture is seen on the book before it is kept', (
    tester,
  ) async {
    final server = _CoverServer();
    await _visit(tester, server, (page) async {
      expect(find.text('From the file'), findsWidgets);
      await page.press('Change cover');
      await page.press('Choose a picture');
      expect(page.picker.asked.single, FileType.image);
      expect(server.said, isEmpty);
      final shown = tester.getSize(find.byType(SeatedPicture));
      expect(shown.width / shown.height, closeTo(3 / 4, .01));
      await page.press('Use this cover');
      expect(server.said, ['PUT']);
      expect(server.own, page.picker.bytes);
      expect(find.byType(CoverChoice), findsNothing);
      expect(find.text('Chosen by you'), findsOneWidget);
      final now = await page.session.cover('3', 240);
      expect(now!.bytes, page.picker.bytes);
    });
  });

  testWidgets('a file is asked for apart from the pictures', (tester) async {
    final server = _CoverServer();
    await _visit(tester, server, (page) async {
      await page.press('Change cover');
      await page.press('Choose a file');
      expect(page.picker.asked.single, FileType.any);
      await page.press('Choose another');
      expect(find.byType(SeatedPicture), findsNothing);
      page.picker.bytes = Uint8List.fromList('not a picture'.codeUnits);
      await page.press('Choose a file', 2);
      expect(
        find.text('That picture can’t be used. Choose another one.'),
        findsOneWidget,
      );
      expect(server.said, isEmpty);
    });
  });

  testWidgets('the cover from the library comes back', (tester) async {
    final server = _CoverServer(found: _kavita, version: 'v0');
    await _visit(tester, server, (page) async {
      expect(find.text('Chosen by you'), findsOneWidget);
      await page.press('Change cover');
      expect(find.text('From Kavita'), findsOneWidget);
      await page.press('Use the cover from Kavita');
      expect(server.said, isEmpty);
      expect(find.text('Your picture will be deleted.'), findsOneWidget);
      await page.press('Use this cover');
      expect(server.said, ['DELETE']);
      expect(find.text('From Kavita'), findsOneWidget);
      final now = await page.session.cover('3', 240);
      expect(now!.bytes, server.earlier);
    });
  });

  testWidgets('a book without a cover goes back to the drawn one', (
    tester,
  ) async {
    final server = _CoverServer(found: {'kind': 'none'}, version: 'v0');
    await _visit(tester, server, (page) async {
      await page.press('Change cover');
      await page.press('Use the drawn cover');
      expect(find.byType(SeatedPicture), findsNothing);
      await page.press('Use this cover');
      expect(server.said, ['DELETE']);
      expect(find.text('Drawn by WordPerch'), findsOneWidget);
    });
  });

  testWidgets('the drawn cover can be chosen over a found one', (tester) async {
    final server = _CoverServer(found: _kavita);
    await _visit(tester, server, (page) async {
      await page.press('Change cover');
      await page.press('Drawn by WordPerch');
      expect(server.said, isEmpty);
      expect(find.textContaining('will be deleted'), findsNothing);
      await page.press('Use this cover');
      expect(server.said, ['DRAWN']);
      expect(find.text('Drawn by WordPerch'), findsOneWidget);
      await page.press('Change cover');
      await page.press('Use the cover from Kavita');
      await page.press('Use this cover');
      expect(server.said.last, 'DELETE');
      expect(find.text('From Kavita'), findsOneWidget);
    });
  });

  testWidgets('the largest text names each cover without breaking a word', (
    tester,
  ) async {
    final server = _CoverServer(found: _kavita);
    await _visit(tester, server, textScale: 3.1, (page) async {
      await page.press('Change cover');
      for (final name in ['From Kavita', 'Drawn by WordPerch']) {
        final label = tester.renderObject<RenderParagraph>(
          find.descendant(
            of: find.byType(CoverChoice),
            matching: find.text(name),
          ),
        );
        expect(
          label.size.width,
          greaterThanOrEqualTo(label.getMinIntrinsicWidth(double.infinity)),
        );
      }
    });
  });

  testWidgets('the largest text centres the line under the cover', (
    tester,
  ) async {
    final server = _CoverServer(found: _kavita);
    await _visit(tester, server, textScale: 3.1, (page) async {
      await page.press('Change cover');
      await page.press('Drawn by WordPerch');
      await page.press('Use this cover');
      final line = find.text('Drawn by WordPerch');
      expect(tester.widget<Text>(line).textAlign, TextAlign.center);
      expect(tester.getCenter(line).dx, closeTo(201, 1));
      expect(tester.getTopLeft(line).dx, greaterThanOrEqualTo(16));
    });
  });

  testWidgets('someone else’s picture isn’t called yours', (tester) async {
    final server = _CoverServer(version: 'v0', you: false);
    await _visit(tester, server, (page) async {
      await page.press('Change cover');
      await page.press('Use the cover from the file');
      expect(find.text('The chosen picture will be deleted.'), findsOneWidget);
    });
  });

  testWidgets('a cover the server refuses stays in the sheet', (tester) async {
    final server = _CoverServer()..refuse = 422;
    await _visit(tester, server, (page) async {
      await page.press('Change cover');
      await page.press('Choose a picture');
      await page.press('Use this cover');
      expect(server.said, ['PUT']);
      expect(find.textContaining('Not saved.'), findsOneWidget);
      expect(find.byType(SeatedPicture), findsOneWidget);
      expect(find.text('Use this cover'), findsOneWidget);
    });
  });

  testWidgets('who may not change the book only sees whose cover it is', (
    tester,
  ) async {
    final server = _CoverServer(version: 'v0', you: false, editable: false);
    await _visit(tester, server, (page) async {
      expect(find.text('Changed in WordPerch'), findsOneWidget);
      expect(find.text('Change cover'), findsNothing);
    });
  });

  for (final (scale, look) in [(1.0, 'PAPER'), (3.1, 'DARK')]) {
    testWidgets('the cover sheet fits at $scale in $look', (tester) async {
      final server = _CoverServer(found: _kavita, version: 'v0');
      await _visit(tester, server, textScale: scale, appearance: look, (
        page,
      ) async {
        await page.press('Change cover');
        await page.press('Choose a picture');
        expect(find.byType(SeatedPicture), findsOneWidget);
      });
    });
  }
}
