import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/adding/facts.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/adding/details.dart';
import 'package:wordperch_playground/reader/adding/pieces.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

class _Library {
  _Library({this.editable = true});
  final bool editable;
  final front = FrontServer(FrontServer.shelf(4));
  final said = <String>[];
  final edits = <String, Object?>{};
  String? someone;
  bool failing = false;
  static const _sent = {
    'title': 'The Blue Room',
    'authors': ['Lena Park'],
    'series': 'The Quiet Coast',
    'number': 2,
    'description': null,
    'date': '2015',
    'language': 'en',
  };

  http.Response _json(Object value) => http.Response(
    jsonEncode(value),
    200,
    headers: {'content-type': 'application/json'},
  );

  Map<String, Object?> _field(String field, Object? value) => {
    'field': field,
    'value': edits.containsKey(field) ? edits[field] : value,
    'source': edits.containsKey(field)
        ? {'kind': 'person', 'you': true}
        : field == someone
        ? {'kind': 'person'}
        : {'kind': 'connection'},
    'editable': editable,
  };

  http.Response? call(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    if (path.startsWith('books/3/details')) {
      final field = path.split('/').last;
      if (request.method != 'GET') said.add('${request.method} $field');
      if (failing && request.method != 'GET') {
        return http.Response(jsonEncode({'code': 'unavailable'}), 503);
      }
      if (request.method == 'PUT') {
        final body = jsonDecode((request as http.Request).body) as Map;
        edits[field] = body['value'];
      } else if (request.method == 'DELETE') {
        edits.remove(field);
      }
      return _json({
        'library': {'name': 'Kavita'},
        'identifiers': <Object>[],
        'fields': [
          for (final MapEntry(:key, :value) in _sent.entries)
            _field(key, value),
        ],
      });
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
        'ownCover': {
          'editable': editable,
          'found': {'kind': 'library', 'name': 'Kavita'},
        },
      });
    }
    return front.call(request);
  }
}

Future<void> _open(
  WidgetTester tester,
  _Library library,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': library.call},
  (tour) async {
    await tour.show(
      BookDetailsPage(
        tour.session,
        const CoverRef(id: '3', title: 'The Blue Room', author: 'Lena Park'),
        ShelvedFacts(tour.session.api, '3', tour.session.refresh),
      ),
    );
    await body(tour);
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a connected book says where its details stay', (tester) async {
    final library = _Library();
    await _open(tester, library, (tour) async {
      expect(find.text('From Kavita'), findsWidgets);
      expect(
        find.text('Your changes stay in WordPerch, not in Kavita.'),
        findsOneWidget,
      );
      expect(find.text('The Quiet Coast, book 2'), findsOneWidget);
      expect(find.text('Go back to the library’s own details'), findsNothing);
      expect(find.text('Remove from library'), findsNothing);
      await tour.tap('The Blue Room');
      await tester.enterText(find.byType(TextField), 'A Blue Room');
      await tour.tap('Save');
      expect(library.said, ['PUT title']);
      expect(
        find.bySemanticsLabel('Title, A Blue Room, Changed by you'),
        findsOneWidget,
      );
      await tour.tap('Go back to the library’s own details');
      await tour.tap('Go back');
      expect(library.said.last, 'DELETE title');
      expect(library.edits, isEmpty);
    });
  });

  testWidgets('a change that isn’t kept stays in the field', (tester) async {
    final library = _Library()..failing = true;
    await _open(tester, library, (tour) async {
      await tour.tap('The Blue Room');
      await tester.enterText(find.byType(TextField), 'A Blue Room');
      await tour.tap('Save');
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.controller!.text, 'A Blue Room');
      expect(library.edits, isEmpty);
      expect(find.textContaining('Not saved.'), findsOneWidget);
      expect(find.byType(SheetProblem), findsOneWidget);
      library.failing = false;
      await tour.tap('Save');
      expect(library.edits, {'title': 'A Blue Room'});
      expect(find.byType(TextField), findsNothing);
    });
  });

  testWidgets('the largest text keeps the series number and the hint', (
    tester,
  ) async {
    await _open(tester, _Library(), textScale: 3.1, (tour) async {
      final series = find.text('The Quiet Coast, book 2');
      expect(
        tester.renderObject<RenderParagraph>(series).didExceedMaxLines,
        false,
      );
      await tour.tap('The Blue Room');
      expect(
        find.text('What you type stays, even when Kavita changes.'),
        findsOneWidget,
      );
    });
  });

  testWidgets('only what may change is offered', (tester) async {
    final library = _Library();
    await _open(tester, library, (tour) async {
      expect(find.bySemanticsLabel('About, Add'), findsOneWidget);
      expect(find.bySemanticsLabel('Publisher, Add'), findsNothing);
    });
  });

  testWidgets('a connected book moves to another series and back', (
    tester,
  ) async {
    final library = _Library();
    await _open(tester, library, (tour) async {
      await tour.tap('The Quiet Coast, book 2');
      expect(
        find.text('What you type stays, even when Kavita changes.'),
        findsOneWidget,
      );
      await tester.enterText(find.byType(TextField).first, 'The Loud Coast');
      await tester.enterText(find.byType(TextField).last, '4');
      await tour.tap('Save');
      expect(library.edits, {'series': 'The Loud Coast', 'number': 4});
      expect(find.text('The Loud Coast, book 4'), findsOneWidget);

      await tour.tap('The Loud Coast, book 4');
      await tester.enterText(find.byType(TextField).first, '');
      await tour.tap('Save');
      expect(library.edits, {'series': null, 'number': null});
      expect(find.bySemanticsLabel('Series, Add'), findsOneWidget);

      await tour.tap('Go back to the library’s own details');
      await tour.tap('Go back');
      expect(library.edits, isEmpty);
      expect(find.text('The Quiet Coast, book 2'), findsOneWidget);
    });
  });

  testWidgets('who may not change it can still read it all', (tester) async {
    final library = _Library(editable: false)..someone = 'title';
    await _open(tester, library, (tour) async {
      expect(find.text('Changed in WordPerch'), findsOneWidget);
      expect(find.text('Change cover'), findsNothing);
      expect(find.textContaining('Your changes stay'), findsNothing);
      expect(find.text('Go back to the library’s own details'), findsNothing);
      expect(find.bySemanticsLabel('About, Add'), findsNothing);
    });
  });

  testWidgets('a connected book fits with the largest text', (tester) async {
    await _open(tester, _Library(), textScale: 3.1, (tour) async {
      expect(find.byType(BookDetailsPage), findsOneWidget);
    });
  });
}
