import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';

Json _book(String id, int chapter, int percent) => {
  'id': id,
  'title': id,
  'library': 'Sea',
  'coverPath': 'books/$id/cover',
  'editionId': 'edition-$id',
  'status': 'reading',
  'chapter': chapter,
  'progressPercent': percent,
};

class _Server {
  Json featured = _book('harbor', 2, 20);
  bool away = false;
  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      if (away) throw http.ClientException('no network');
      return http.Response(
        jsonEncode({
          'readerName': 'ann',
          'canRead': true,
          'featured': featured,
          'books': [featured],
          'notes': <Json>[],
          'reading': [featured],
          'upNext': <Json>[],
          'shelves': <Json>[],
        }),
        200,
        headers: {'content-type': 'application/json'},
      );
    }),
  );
}

ReadingSpot _left(Json book, int chapter, int percent) => ReadingSpot(
  CatalogBook.fromJson(book),
  ReadingWay.page,
  chapter,
  percent,
  here: true,
);

void main() {
  void session(
    String name,
    Future<void> Function(_Server, LibrarySession) body,
  ) => test(
    name,
    () => DeviceStorage({}).isolate(() async {
      TestWidgetsFlutterBinding.ensureInitialized();
      final server = _Server();
      final access = Access(server.api, browser: false);
      final session = LibrarySession(
        access,
        ReaderIdentity.fromJson({
          'id': 'ann',
          'name': 'ann',
          'role': 'reader',
          'permissions': <String, dynamic>{},
        }),
      );
      addTearDown(session.dispose);
      await session.home;
      await body(server, session);
    }),
  );

  Future<(String, int?)?> spot(LibrarySession session) async {
    await pumpEventQueue();
    final now = session.readingSpot.value;
    return now == null ? null : (now.book.id, now.chapter);
  }

  session('coming back shows what was read on another device', (
    server,
    session,
  ) async {
    session.rememberReading(_left(server.featured, 2, 20));
    var told = 0;
    session.addListener(() => told++);
    server.featured = _book('lights', 6, 70);
    await session.returned();
    expect((await session.home).featured?.id, 'lights');
    expect(await spot(session), ('lights', 6));
    expect(told, 1, reason: 'the pages in view read again');
  });

  session('the place just left here stays as it was', (server, session) async {
    final left = _left(server.featured, 2, 20);
    session.rememberReading(left);
    await session.returned();
    await pumpEventQueue();
    expect(session.readingSpot.value, same(left));
  });

  session('turning to another page reads again, though not every time', (
    server,
    session,
  ) async {
    server.featured = _book('lights', 6, 70);
    await session.turnedTo();
    expect((await session.home).featured?.id, 'harbor');
    await session.turnedTo(fresh: Duration.zero);
    expect((await session.home).featured?.id, 'lights');
  });

  session('coming back without a network keeps what is shown', (
    server,
    session,
  ) async {
    session.rememberReading(_left(server.featured, 3, 31));
    server.away = true;
    await session.returned();
    expect(await spot(session), ('harbor', 3));
    expect((await session.home).featured?.id, 'harbor');
  });
}
