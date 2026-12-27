import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;

import 'support/phone_tour.dart';

class _Folders {
  _Folders(this.names);
  final List<String> names;
  final sent = <Json>[];
  final folders = <Json>[];
  bool listed = false;
  int asked = 0;

  Json get _video => {
    'sources': [
      {
        'id': 'files',
        'name': 'Video files',
        'readers': ['owner'],
        'sections': [
          for (final name in names)
            {
              'id': name.toLowerCase(),
              'name': name,
              'readers': ['owner'],
            },
        ],
        'folders': {
          'label': 'Video folders',
          'folders': folders,
          'available': folders.isEmpty ? ['Films'] : const <String>[],
          'reachable': true,
        },
      },
    ],
  };

  http.Response _answer(http.BaseRequest request) {
    if (request is http.Request && request.method == 'PUT') {
      sent.add(jsonDecode(request.body) as Json);
    }
    return http.Response(
      jsonEncode(_video),
      200,
      headers: {'content-type': 'application/json'},
    );
  }

  http.Response _add(http.BaseRequest request) {
    folders.add({
      'id': 'one',
      'directory': 'Films',
      'ready': 0,
      'waiting': 0,
      'unreadable': 0,
    });
    return _answer(http.Request('GET', request.url));
  }

  http.Response _shelf(http.BaseRequest request) {
    asked++;
    return http.Response(
      jsonEncode({
        'films': listed,
        'series': false,
        'works': [
          if (listed)
            {
              'work': 'tide',
              'kind': 'film',
              'title': 'Tide',
              'pictures': const <Json>[],
            },
        ],
      }),
      200,
      headers: {'content-type': 'application/json'},
    );
  }

  Map<String, Object> get replies => {
    'POST admin/plugins/files/folders': _add,
    'GET me/video': _shelf,
    'GET admin/video': _answer,
    'PUT admin/video/sources/files/readers': _answer,
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  void visit(
    String name,
    List<String> names,
    Future<void> Function(PhoneTour tour, _Folders folders) body,
  ) => testWidgets(name, (tester) async {
    final folders = _Folders(names);
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['admin', 'video']);
        await body(tour, folders);
      },
      screen: const Size(402, 874),
      replies: folders.replies,
    );
  }, variant: const TargetPlatformVariant({TargetPlatform.iOS}));

  visit('Each folder says who can watch it', ['Films', 'Cartoons'], (
    tour,
    folders,
  ) async {
    expect(find.text('Who can watch Films'), findsOne);
    expect(find.text('Who can watch Cartoons'), findsOne);
    expect(find.text('Who can watch these'), findsNothing);
    await tour.tester.tap(find.text('A reader').last);
    await tour.settle();
    final asked = folders.sent.single;
    expect(asked['section'], 'cartoons');
    expect(asked['readers'], unorderedEquals(['owner', 'user']));
  });

  visit('One folder needs one list', ['Films'], (tour, folders) async {
    expect(find.text('Who can watch these'), findsOne);
    expect(find.text('Who can watch Films'), findsNothing);
    await tour.tap('A reader');
    expect(folders.sent.single.containsKey('section'), isFalse);
  });

  visit('A folder just added brings its films to the Library', ['Films'], (
    tour,
    folders,
  ) async {
    final before = folders.asked;
    await tour.tap('Add a folder');
    await tour.tap('Films');
    await tour.tapStarting('Add ');
    expect(find.textContaining('Reading'), findsWidgets);
    folders
      ..listed = true
      ..folders.first['ready'] = 1
      ..folders.first['lookedAt'] = 5;
    for (var i = 0; i < 12; i++) {
      await tour.tester.pump(const Duration(seconds: 1));
    }
    await tour.settle();
    expect(folders.asked, greaterThan(before));
    await tour.visit(['library']);
    await tour.settle(20);
    expect(find.text('Films'), findsWidgets);
    await tour.tester.pump(const Duration(minutes: 2));
    final settled = folders.asked;
    await tour.tester.pump(const Duration(minutes: 2));
    expect(folders.asked, settled);
  });
}
