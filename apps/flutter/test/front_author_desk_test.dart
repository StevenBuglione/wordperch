import 'dart:convert';
import 'dart:ui' as ui;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/author_desk.dart';
import 'package:wordperch_playground/reader/front/group_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/portrait.dart';
import 'package:wordperch_playground/ui/sendable_picture.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

final _dot = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
);
const _admin = {'kind': 'admin', 'name': 'You'};
const _found = {
  'kind': 'source',
  'name': 'Wikipedia',
  'licence': 'CC BY-SA 4.0',
  'creator': 'A. Photographer',
  'link': 'https://example.org/mae',
};

class _Pictures extends FilePicker {
  _Pictures(this.bytes);
  final Uint8List? bytes;
  FileType? asked;

  @override
  Future<FilePickerResult?> pickFiles({
    String? dialogTitle,
    String? initialDirectory,
    FileType type = FileType.any,
    List<String>? allowedExtensions,
    void Function(FilePickerStatus)? onFileLoading,
    bool? allowCompression,
    int compressionQuality = 0,
    bool allowMultiple = false,
    bool withData = false,
    bool withReadStream = false,
    bool lockParentWindow = false,
    bool readSequential = false,
  }) async {
    asked = type;
    return switch (bytes) {
      final found? => FilePickerResult([
        PlatformFile(name: 'face.png', size: found.length, bytes: found),
      ]),
      null => null,
    };
  }
}

Future<Uint8List> _drawn(int width, int height) async {
  final recorder = ui.PictureRecorder();
  ui.Canvas(recorder).drawColor(Colors.teal, BlendMode.src);
  final picture = recorder.endRecording();
  final image = await picture.toImage(width, height);
  final data = await image.toByteData(format: ui.ImageByteFormat.png);
  image.dispose();
  picture.dispose();
  return data!.buffer.asUint8List();
}

class _Desk {
  _Desk({
    this.biography,
    this.portrait,
    this.admin = true,
    this.finds = true,
    this.older = false,
  });
  static const text = 'She kept the harbour lamps lit.';
  final bool admin, finds, older;
  String? biography, portrait;
  int status = 200;
  final sent = <String>[];
  final languages = <String?>[];
  late final server = FrontServer(FrontServer.shelf(4), people: {});

  Map<String, Object?> get shown => {
    if (biography != null && biography != 'nothing')
      'biography': {
        'text': biography == 'found' ? text : biography,
        'source': biography == 'found' ? _found : _admin,
      },
    if (portrait != null && portrait != 'nothing')
      'portrait': {
        'version': portrait,
        'width': 300,
        'height': 300,
        'source': portrait == 'found' ? _found : _admin,
      },
  };

  static String _choice(String? value) => switch (value) {
    null || 'found' => 'found',
    'nothing' => 'nothing',
    _ => 'own',
  };

  void _change(String method, String field, List<int> body) {
    final value = switch (method) {
      'PUT' when field == 'biography' =>
        (jsonDecode(utf8.decode(body)) as Map)['text'] as String,
      'PUT' => 'own',
      'DELETE' => 'nothing',
      _ => finds ? 'found' : null,
    };
    field == 'biography' ? biography = value : portrait = value;
  }

  http.Response? call(http.BaseRequest request) {
    final path = Uri.decodeComponent(request.url.path.split('/api/v2/').last);
    http.Response json(Object value, [int code = 200]) => http.Response.bytes(
      utf8.encode(jsonEncode(value)),
      code,
      headers: {'content-type': 'application/json'},
    );
    if (path == 'admin/overview' || path.startsWith('admin/authors/')) {
      if (!admin) return json({'code': 'admin_required'}, 403);
      if (path == 'admin/overview') return json(<String, Object?>{});
      if (request.method != 'GET') {
        final parts = path.split('/');
        sent.add('${request.method} ${parts.skip(3).join('/')}');
        if (sent.last == 'PUT portrait' &&
            request.headers['content-type'] != 'application/octet-stream') {
          return json({'code': 'expected_binary'}, 415);
        }
        if (status != 200) return json({'code': 'invalid_portrait'}, status);
        _change(request.method, parts[3], (request as http.Request).bodyBytes);
      }
      return json({
        'id': 'Mae Linden',
        'choices': {
          'biography': _choice(biography),
          'portrait': _choice(portrait),
        },
        if (!older)
          'found': finds
              ? {'portrait': _found, 'biography': _found}
              : <String, Object?>{},
        ...shown,
      });
    }
    if (path.endsWith('/portrait')) {
      return http.Response.bytes(
        _dot,
        200,
        headers: {'content-type': 'image/png'},
      );
    }
    if (path == 'authors/Mae Linden') {
      languages.add(request.url.queryParameters['language']);
    }
    server.people['Mae Linden'] = shown;
    return server.call(request);
  }
}

Future<void> _open(
  WidgetTester tester,
  _Desk desk,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': desk.call},
  (tour) async {
    await tour.tap('Library');
    final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
    showGroup(
      tester.element(find.byType(FrontLibrary)),
      shelf.session,
      shelf.open,
      GroupType.author,
      'Mae Linden',
    ).ignore();
    await tour.settle();
    await body(tour);
  },
);

Future<void> _hold(WidgetTester tester, PhoneTour tour, Finder on) async {
  await tester.longPress(on.first);
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'A picture opens its maker, its licence and the page it is from',
    (tester) async {
      final opened = <Object?>[];
      final desk = _Desk(biography: 'found', portrait: 'found', admin: false);
      await _open(tester, desk, (tour) async {
        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          const MethodChannel('plugins.flutter.io/url_launcher'),
          (call) async {
            opened.add((call.arguments as Map)['url']);
            return true;
          },
        );
        await tester.tap(find.byType(RoundPortrait).first);
        await tour.settle();
        final sources = find.text('A. Photographer\nCC BY-SA 4.0\nWikipedia');
        expect(sources, findsNWidgets(2));
        for (final source in [sources.last, sources.first]) {
          await tester.tap(source);
          await tour.settle();
        }
        expect(opened, ['https://example.org/mae', 'https://example.org/mae']);
      });
    },
  );

  testWidgets('an admin holds the portrait to change what is shown', (
    tester,
  ) async {
    final desk = _Desk(biography: 'found', portrait: 'found');
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.byType(RoundPortrait));
      expect(find.text('Choose a picture'), findsOneWidget);
      expect(find.text('Write a biography'), findsOneWidget);
      expect(find.text('Use the picture from Wikipedia'), findsNothing);
      await tour.tap('Remove picture');
      expect(desk.sent, ['DELETE portrait']);
      expect(find.byType(RoundPortrait), findsNothing);
      await _hold(tester, tour, find.text('Mae Linden').hitTestable());
      expect(find.text('Remove picture'), findsNothing);
      await tour.tap('Use the picture from Wikipedia');
      expect(desk.sent.last, 'POST portrait/found');
      expect(find.byType(RoundPortrait), findsOneWidget);
    });
  });

  testWidgets('an author is opened in the language of the app', (tester) async {
    final desk = _Desk(biography: 'found', admin: false);
    await _open(tester, desk, (tour) async {
      expect(desk.languages.toSet(), {'en'});
      desk.languages.clear();
      StyleScope.of(
        tester.element(find.byType(FrontGroup)),
      )!.change((s) => s.setLanguage('es'));
      await tour.settle();
      expect(desk.languages.toSet(), {'es'});
      expect(find.byType(RoundPortrait), findsNothing);
      expect(find.text(_Desk.text), findsOneWidget);
    });
  });

  testWidgets('a reader is offered nothing to change', (tester) async {
    final desk = _Desk(biography: 'found', portrait: 'found', admin: false);
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.byType(RoundPortrait));
      expect(find.text('Choose a picture'), findsNothing);
      expect(
        find.text('A. Photographer\nCC BY-SA 4.0\nWikipedia'),
        findsNWidgets(2),
      );
      expect(find.byType(AuthorChangeButton), findsNothing);
    });
  });

  testWidgets('an author with nothing known has the choices at the top', (
    tester,
  ) async {
    final desk = _Desk();
    await _open(tester, desk, (tour) async {
      await tour.tap('Change picture or biography');
      await tour.tap('Write a biography');
      await tester.enterText(find.byType(TextField), 'She writes about tides.');
      await tour.settle();
      await tour.tap('Save');
      expect(desk.sent, ['PUT biography']);
      expect(find.byType(FrontGroup), findsOneWidget);
      expect(find.byType(AuthorChangeButton), findsNothing);
    });
  });

  testWidgets('a reader sees no choices for an author with nothing known', (
    tester,
  ) async {
    await _open(tester, _Desk(admin: false), (tour) async {
      expect(find.byType(FrontGroup), findsOneWidget);
      expect(find.byType(AuthorChangeButton), findsNothing);
    });
  });

  testWidgets('a chosen picture is sent and shown', (tester) async {
    final picker = _Pictures(_dot);
    FilePicker.platform = picker;
    final desk = _Desk();
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.text('Mae Linden').hitTestable());
      await tour.tap('Choose a picture');
      expect(picker.asked, FileType.image);
      expect(desk.sent, ['PUT portrait']);
      expect(find.byType(RoundPortrait), findsOneWidget);
    });
  });

  testWidgets('a refused picture says so and changes nothing', (tester) async {
    FilePicker.platform = _Pictures(_dot);
    final desk = _Desk()..status = 400;
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.text('Mae Linden').hitTestable());
      await tour.tap('Choose a picture');
      expect(
        find.text('That picture can’t be used. Choose another one.'),
        findsOneWidget,
      );
      expect(find.byType(RoundPortrait), findsNothing);
    });
  });

  testWidgets('found words are never put in the editor as your own', (
    tester,
  ) async {
    final desk = _Desk(biography: 'found', portrait: 'found');
    await _open(tester, desk, (tour) async {
      await tour.tapStarting('Picture of Mae Linden');
      await tour.tap('Change picture or biography');
      await tour.tap('Write a biography');
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.controller!.text, isEmpty);
      expect(find.text('Save'), findsNothing);
      await tester.enterText(find.byType(TextField), 'She writes about tides.');
      await tour.settle();
      await tour.tap('Save');
      expect(desk.biography, 'She writes about tides.');
      expect(find.byType(TextField), findsNothing);
      expect(find.textContaining('She writes about tides.'), findsWidgets);
    });
  });

  testWidgets('your own words are asked about before they go', (tester) async {
    final desk = _Desk(biography: 'Mine.', portrait: 'found', finds: false);
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.byType(RoundPortrait));
      expect(find.text('Edit biography'), findsOneWidget);
      await tour.tap('Use the found biography');
      expect(find.text('Your text will be deleted.'), findsOneWidget);
      await tour.tap('Cancel');
      expect(desk.sent, isEmpty);
      await _hold(tester, tour, find.byType(RoundPortrait));
      await tour.tap('Use the found biography');
      await tour.tap('Delete');
      expect(desk.sent, ['POST biography/found']);
      expect(
        find.text('No biography of this author was found.'),
        findsOneWidget,
      );
    });
  });

  testWidgets('a server from before own covers still offers every choice', (
    tester,
  ) async {
    final desk = _Desk(biography: 'Mine.', portrait: 'own', older: true);
    await _open(tester, desk, (tour) async {
      await _hold(tester, tour, find.byType(RoundPortrait));
      expect(find.text('Edit biography'), findsOneWidget);
      expect(find.text('Use the found biography'), findsOneWidget);
    });
  });

  testWidgets('the choices fit at the largest text size', (tester) async {
    final desk = _Desk(biography: 'Mine.', portrait: 'own');
    await _open(tester, desk, textScale: 53 / 17, (tour) async {
      await _hold(tester, tour, find.byType(RoundPortrait));
      expect(find.text('Choose a picture'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('only pictures are sent, no larger than the server keeps', (
    tester,
  ) async {
    await tester.runAsync(() async {
      expect(await sendablePicture(_dot), _dot);
      final wide = await _drawn(3200, 2000);
      final sent = await sendablePicture(wide);
      final codec = await ui.instantiateImageCodec(sent!);
      final image = (await codec.getNextFrame()).image;
      expect((image.width, image.height), (1600, 1000));
      image.dispose();
      codec.dispose();
      expect(
        await sendablePicture(Uint8List.fromList('not a picture'.codeUnits)),
        isNull,
      );
    });
  });
}
