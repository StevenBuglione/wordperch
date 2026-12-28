import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/film_number.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _iphone = TargetPlatformVariant({TargetPlatform.iOS});

Json _film(
  String id,
  String title, {
  int? year,
  int copies = 1,
  int trailers = 0,
}) => {
  'id': id,
  'kind': 'film',
  'title': title,
  'year': ?year,
  'identifiers': <Json>[],
  'copies': copies,
  'trailers': trailers,
};

class _Server {
  _Server({this.films = const [], this.series});
  final List<Json> films;
  final String? series;
  bool locked = false;
  final links = <Json>[];
  final sent = <(String, Json)>[];

  http.Response? answer(http.BaseRequest request) =>
      switch (request.url.pathSegments.skip(2).toList()) {
        ['me', 'books', _, 'screen'] => _shown(request),
        ['admin', 'screen', 'links'] => _links(request),
        ['admin', 'screen', 'links', _] => _one(request),
        ['admin', 'screen', 'films'] => _search(request),
        ['admin', 'video'] => _video(request),
        _ => null,
      };

  http.Response _say(Object body, [int status = 200]) => http.Response.bytes(
    utf8.encode(jsonEncode(body)),
    status,
    headers: {'content-type': 'application/json'},
  );

  http.Response? _shown(http.BaseRequest _) => _say({
    'films': [
      for (final link in links)
        {
          'work': (link['film'] as Json)['id'],
          'kind': 'film',
          'title': (link['film'] as Json)['title'],
          'year': ?(link['film'] as Json)['year'],
          'relation': 'adaptation',
          'trailer': (link['film'] as Json)['trailers'] != 0,
          'watchable': false,
          'pictures': <Json>[],
        },
    ],
  });

  http.Response get _now => _say({'links': links, 'series': ?series});

  Json _said(Json film) => film['film'] == null
      ? _film(
          'typed',
          (film['named'] as Json)['title'] as String,
          year: (film['named'] as Json)['year'] as int?,
          copies: 0,
        )
      : films.firstWhere((one) => one['id'] == film['film']);

  http.Response? _links(http.BaseRequest request) {
    if (locked) return _say({'error': 'owner_required'}, 403);
    if (request.method == 'POST') {
      final body = jsonDecode((request as http.Request).body) as Json;
      sent.add(('add', body));
      links.add({
        'id': 'l${links.length + 1}',
        'about': body['about'],
        'relation': 'adaptation',
        'film': _said(body['film'] as Json),
        'suggestions': <Json>[],
      });
    }
    return _now;
  }

  http.Response? _one(http.BaseRequest request) {
    final id = request.url.pathSegments.last;
    if (request.method == 'DELETE') {
      sent.add(('remove', {'link': id}));
      links.removeWhere((link) => link['id'] == id);
      return _now;
    }
    final body = jsonDecode((request as http.Request).body) as Json;
    sent.add(('change', body));
    final link = links.firstWhere((link) => link['id'] == id);
    link['film'] = _said(body);
    link['suggestions'] = <Json>[];
    return _now;
  }

  http.Response? _search(http.BaseRequest request) {
    final words = request.url.queryParameters['words']?.toLowerCase() ?? '';
    return _say({
      'films': [
        for (final film in films)
          if ((film['title'] as String).toLowerCase().contains(words)) film,
      ],
      'more': false,
    });
  }

  http.Response? _video(http.BaseRequest _) => _say({
    'sources': [
      {
        'id': 'wordperch-video-files',
        'name': 'Video files',
        'readers': ['r1'],
        'sections': <Json>[],
      },
    ],
  });
}

Future<void> _picture(PhoneTour tour, String name) async {
  final folder = Platform.environment['FILM_PICTURES'];
  if (folder != null) await tour.photograph('$folder/$name.png');
}

Future<void> _tour(
  WidgetTester tester,
  _Server server,
  Future<void> Function(PhoneTour tour) body, {
  String state = 'owner',
}) async {
  await PhoneTour.run(
    tester,
    (tour) async {
      await tour.visit(['book', tour.book.id]);
      await tour.tap('Details');
      await body(tour);
    },
    screen: _phone,
    state: state,
    replies: {'*': server.answer},
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a film in the folder is linked to a book', (tester) async {
    final server = _Server(
      films: [
        _film('w1', 'Tide', year: 2020, trailers: 1),
        _film('w2', 'Vale', year: 2018),
      ],
    );
    await _tour(tester, server, (tour) async {
      await _picture(tour, '1-details');
      await tour.tapStarting('Film or series');
      await _picture(tour, '2-empty');
      await tour.tap('Add a film or series');
      await _picture(tour, '3-find');
      expect(
        tour.labels,
        contains('Your video folder has nothing with that title.'),
      );
      await tour.tapStarting('Tide, Film');
      expect(server.sent.single.$1, 'add');
      expect(server.sent.single.$2['about'], 'book');
      expect(tour.labels, containsAll(['Tide', 'Trailer ready']));
      await _picture(tour, '4-linked');
      await tour.tap('Choose another');
      expect(
        tour.labels,
        isNot(contains('Your video folder has nothing with that title.')),
      );
      await tour.tapStarting('Vale, Film');
      expect(server.sent.last.$1, 'change');
      expect(tour.labels, contains('Vale'));
      await tour.tap('Choose another');
      await tour.tapStarting('Tide, Film');
      await tour.tap('Back');
      expect(
        tour.labels.where((label) => label.startsWith('Film or series')),
        contains('Film or series, Tide (2020) · Trailer ready'),
      );
    });
  }, variant: _iphone);

  testWidgets('a film nobody has yet is typed in for the whole series', (
    tester,
  ) async {
    final server = _Server(series: 'The River Gate');
    await _tour(tester, server, (tour) async {
      await tour.tapStarting('Film or series');
      await tour.tap('Add a film or series');
      await tour.tap('All of The River Gate');
      await tour.tap('Type it in');
      final fields = find.byType(TextField).hitTestable();
      await tester.enterText(fields.at(0), 'Harbour');
      await tester.enterText(fields.at(1), '20');
      await tour.tap('Save');
      expect(tour.labels, contains('Type the year as four numbers.'));
      await tester.enterText(fields.at(1), '2019');
      await tester.enterText(fields.at(2), 'harbour');
      await tour.tap('Save');
      expect(tour.labels, contains('An IMDb number looks like tt0000001.'));
      expect(server.sent, isEmpty);
      await _picture(tour, '5-typed');
      await tester.enterText(fields.at(2), 'tt0000009');
      await tour.tap('Save');
      final (_, body) = server.sent.single;
      expect(body['about'], 'series');
      expect((body['film'] as Json)['named'], {
        'kind': 'film',
        'title': 'Harbour',
        'year': 2019,
        'identifiers': [
          {'kind': 'imdb', 'value': 'tt0000009'},
        ],
      });
      expect(tour.labels, containsAll(['Harbour', 'No trailer yet']));
      await _picture(tour, '6-series');
    });
  }, variant: _iphone);

  testWidgets('a film with the same name is asked about, then removed', (
    tester,
  ) async {
    final found = _film('w1', 'Tide', year: 2020, trailers: 1);
    final server = _Server(films: [found])
      ..links.add({
        'id': 'l1',
        'about': 'book',
        'relation': 'adaptation',
        'film': _film('typed', 'Tide', year: 2020, copies: 0),
        'suggestions': [found],
      });
    await _tour(tester, server, (tour) async {
      await tour.tapStarting('Film or series');
      await _picture(tour, '7-suggestion');
      await tour.tapStarting('Is it Tide (2020)?');
      expect(server.sent.single.$1, 'change');
      expect(server.sent.single.$2['film'], 'w1');
      expect(tour.labels, contains('Trailer ready'));
      await tour.tap('Remove link');
      await tour.tap('Remove');
      expect(server.sent.last.$1, 'remove');
      expect(tour.labels, contains('Add a film or series'));
    });
  }, variant: _iphone);

  test('an IMDb number is found in what people paste', () {
    expect(filmNumber('tt0000001'), 'tt0000001');
    expect(
      filmNumber(' https://example.test/title/tt12345678/?x=1 '),
      'tt12345678',
    );
    expect(filmNumber('0000001'), 'tt0000001');
    expect(filmNumber('harbour'), null);
    expect(filmNumber('tt12'), null);
    expect(
      [filmYear('2019'), filmYear('19'), filmYear('')],
      [2019, null, null],
    );
  });
}
