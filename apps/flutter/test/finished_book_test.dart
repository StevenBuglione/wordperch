import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/audiobook.dart';
import 'support/phone_tour.dart';
import 'support/pictures.dart';

const _phone = Size(402, 874),
    _web = Size(1440, 900),
    _tablet = Size(820, 1180);
final _ended = DateTime(DateTime.now().year, 1, 2, 12);

Json _whole({required bool recorded, DateTime? ended}) => {
  'canRead': !recorded,
  'book': {
    'id': 'test',
    'library': 'Sea',
    'status': 'finished',
    'title': 'The Lamplighters',
    'author': 'Tobias Wren',
    'authors': ['Tobias Wren'],
    'progressPercent': 100,
    'chapter': 3,
    'chapters': 3,
    'chapterTitle': 'Soundings',
    'finishedAt': (ended ?? _ended).millisecondsSinceEpoch ~/ 1000,
    if (recorded)
      'recording': {
        'id': 'night-ferry',
        'alone': true,
        'playable': true,
        'format': 'mp3',
        'narrator': 'Jonah Reed',
        'lengthMs': 3600000,
        'percent': 100,
        'leftMs': 0,
        'latest': true,
      },
  },
  'sections': <Json>[],
  'notes': <Json>[],
};

Json _sound() {
  final audio = AudiobookServer();
  return {
    'audiobook': audio.book,
    'leftOut': 0,
    'version': audio.version,
    'parts': audio.parts,
    'chapters': audio.chapters,
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (size, language, recorded, line, name) in [
    (_phone, 'en', false, 'Finished Jan 2', 'Read Again'),
    (_phone, 'es', false, 'Terminado el 2 ene', 'Volver a leer'),
    (_phone, 'en', true, 'Finished Jan 2', 'Listen Again'),
    (_tablet, 'en', false, 'Finished Jan 2', 'Read Again'),
    (_web, 'en', false, 'Finished Jan 2', 'Read Again'),
    (_web, 'es', true, 'Terminado el 2 ene', 'Volver a escuchar'),
  ]) {
    final shape = '${size.width.round()}-$language${recorded ? '-heard' : ''}';
    testWidgets('a finished book says when and starts anew at $shape', (
      tester,
    ) async {
      final whole = _whole(recorded: recorded);
      await PhoneTour.run(
        tester,
        screen: size,
        replies: {
          'books/test/detail': whole,
          '*': (http.BaseRequest request) =>
              request.url.path.endsWith('audiobooks/night-ferry')
              ? http.Response(jsonEncode(_sound()), 200)
              : null,
        },
        (tour) async {
          final asked = <ReadingWay?>[];
          tour.session.readAgain = (_, {way}) => asked.add(way);
          StyleScope.of(tour.context)!.change((s) => s.setLanguage(language));
          (tester.state(find.byType(Workspace)) as dynamic).open(
            CatalogBook.fromJson(whole['book'] as Json),
          );
          await tour.settle(24);
          await takePicture(tester, 'page-$shape');
          expect(find.text(line).hitTestable(), findsOneWidget);
          expect(find.textContaining('100'), findsNothing);
          await tester.tap(find.text(name).hitTestable());
          await tour.settle();
          expect(asked, hasLength(1));
        },
      );
    });
  }

  testWidgets('an earlier year is named', (tester) async {
    final whole = _whole(recorded: false, ended: DateTime(2021, 12, 27, 12));
    await PhoneTour.run(
      tester,
      screen: _phone,
      replies: {'books/test/detail': whole},
      (tour) async {
        await tour.show(
          BookDetails(
            tour.session,
            CatalogBook.fromJson(whole['book'] as Json),
            (_) {},
            (_, _, [_]) {},
            listen: (_) {},
          ),
        );
        await tour.settle(24);
        expect(find.textContaining('2021').hitTestable(), findsWidgets);
        expect(find.textContaining('Finished'), findsOneWidget);
      },
    );
  });

  testWidgets('Read Again first clears the mark, then saves the beginning', (
    tester,
  ) async {
    final sent = <(String, Object?)>[];
    http.Response? watch(http.BaseRequest request) {
      if (request.method != 'PUT') return null;
      final path = request.url.path.split('/api/v2/').last;
      sent.add((path, jsonDecode((request as http.Request).body)));
      return null;
    }

    await PhoneTour.run(tester, screen: _phone, replies: {'*': watch}, (
      tour,
    ) async {
      final book = tour.book;
      tour.session.readAgain!(book, way: ReadingWay.page);
      await tour.settle(40);
      final marks = sent.indexWhere((one) => one.$1.endsWith('/marks'));
      final place = sent.indexWhere((one) => one.$1.endsWith('/progress'));
      expect(sent[marks].$2, {'finished': false});
      expect(place, greaterThan(marks));
      expect(sent[place].$2, containsPair('offset', 0));
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('nothing opens when the server cannot be asked', (tester) async {
    var places = 0;
    http.Response? refuse(http.BaseRequest request) {
      if (request.url.path.endsWith('/marks') && request.method == 'PUT') {
        return http.Response('{}', 503);
      }
      if (request.url.path.endsWith('/progress') && request.method == 'PUT') {
        places++;
      }
      return null;
    }

    await PhoneTour.run(tester, screen: _phone, replies: {'*': refuse}, (
      tour,
    ) async {
      tour.session.readAgain!(tour.book, way: ReadingWay.page);
      await tour.settle(30);
      expect(places, 0);
      expect(find.text('Library').hitTestable(), findsWidgets);
    });
  });
}
