import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/form_sheet.dart';

import 'support/phone_tour.dart';

const _smart = {
  'id': 'sample',
  'name': 'Winter reading',
  'kind': 'smart',
  'mine': true,
  'books': 12,
  'description': 'Long evenings',
  'sort': 'added',
  'rules': {
    'states': ['unread'],
    'genres': ['Mystery'],
    'maxHours': 12,
  },
};

class _Shelves {
  final saved = <Map<String, dynamic>>[];
  final asked = <Map<String, dynamic>>[];

  Map<String, Object> get replies => {
    'me/shelves/sample': _smart,
    'POST me/shelves/preview': (http.BaseRequest request) {
      asked.add(_body(request));
      return http.Response('{"books": 7}', 200);
    },
    for (final way in ['POST me/shelves', 'PUT me/shelves/sample'])
      way: (http.BaseRequest request) {
        saved.add(_body(request));
        return http.Response(jsonEncode(_smart), 200);
      },
  };

  static Map<String, dynamic> _body(http.BaseRequest request) =>
      jsonDecode((request as http.Request).body) as Map<String, dynamic>;
}

Future<void> _open(PhoneTour tour, String button) async {
  await tour.visit(
    button == 'Edit'
        ? ['shelf', 'shelf', 'sample', 'Winter reading']
        : ['library', 'shelves'],
  );
  await tour.settle(20);
  await tour.tap(button);
  await tour.settle(20);
}

Finder _field(String name) => find.byWidgetPredicate(
  (w) => w is Semantics && w.properties.label == name && w.child is FormField,
);

void main() {
  for (final (window, screen) in const [
    ('a phone', Size(402, 874)),
    ('a wide window', Size(1440, 900)),
  ]) {
    void check(String what, Future<void> Function(PhoneTour, _Shelves) body) {
      final shelves = _Shelves();
      testWidgets(
        '$what in $window',
        (tester) => PhoneTour.run(
          tester,
          (tour) => body(tour, shelves),
          screen: screen,
          replies: shelves.replies,
        ),
      );
    }

    check('a shelf form has the rows of Settings', (tour, _) async {
      for (final button in ['New collection', 'New smart shelf', 'Edit']) {
        await _open(tour, button);
        for (final old in [ChoiceChip, FilterChip, SwitchListTile]) {
          expect(find.byType(old), findsNothing, reason: '$button has $old');
        }
        expect(find.byType(FormAction), findsOneWidget, reason: button);
        await tour.tap('Back');
        await tour.settle(20);
      }
    });

    check('a shelf without a name cannot be saved', (tour, shelves) async {
      await _open(tour, 'New collection');
      FormAction save() => tour.tester.widget(find.byType(FormAction));
      expect(save().onPressed, isNull);
      await tour.tester.enterText(_field('Name'), 'Beach');
      await tour.settle(3);
      expect(save().onPressed, isNotNull);
      await tour.tap('Share with your household');
      await tour.tap('Save');
      await tour.settle(20);
      expect(shelves.saved.single, {
        'kind': 'collection',
        'name': 'Beach',
        'sort': 'manual',
        'home': false,
        'shared': true,
      });
    });

    check('rules chosen on their pages are saved', (tour, shelves) async {
      await _open(tour, 'Edit');
      expect(tour.labels, containsAll(['Unread', 'Mystery', '7 books']));
      await tour.tap('Read state');
      await tour.settle(20);
      await tour.steps(['Reading', 'Back']);
      await tour.settle(20);
      expect(tour.labels, contains('Unread or Reading'));
      await tour.tap('Genres');
      await tour.settle(20);
      await tour.tester.enterText(_field('Add a genre'), '#Gothic');
      await tour.tap('Back');
      await tour.settle(20);
      expect(tour.labels, contains('Mystery or Gothic'));
      await tour.tap('Authors');
      await tour.settle(20);
      await tour.tester.enterText(_field('Find an author'), 'mae');
      await tour.settle(3);
      expect(tour.labels, isNot(contains('Ada Wren')));
      await tour.steps(['Mae Linden', 'Back']);
      await tour.settle(20);
      expect(tour.labels, contains('1 author'));
      expect(shelves.asked.last['genres'], ['Mystery', 'Gothic']);
      await tour.tap('Save');
      await tour.settle(20);
      expect(shelves.saved.single['rules'], {
        'authors': ['003'],
        'genres': ['Mystery', 'Gothic'],
        'states': ['unread', 'reading'],
        'maxHours': 12,
      });
      expect(shelves.saved.single['description'], 'Long evenings');
    });

    check('a wrong length is said beside it', (tour, shelves) async {
      await _open(tour, 'Edit');
      await tour.tester.ensureVisible(_field('Longest'));
      await tour.tester.enterText(_field('Longest'), 'a few');
      await tour.settle(6);
      const said = 'Write a length in hours, such as 2 or 1.5.';
      expect(find.text(said), findsOneWidget);
      await tour.tap('Save');
      await tour.settle(6);
      expect(find.text(said).hitTestable(), findsWidgets);
      expect(shelves.saved, isEmpty);
    });

    check('a filled field keeps its name for a screen reader', (tour, _) async {
      final words = tour.tester.ensureSemantics();
      await _open(tour, 'Edit');
      for (final (name, value) in [
        ('Name', 'Winter reading'),
        ('Description (optional)', 'Long evenings'),
        ('Longest', '12'),
      ]) {
        await tour.tester.ensureVisible(_field(name));
        await tour.settle(3);
        expect(
          find.semantics.byPredicate((node) {
            final said = node.getSemanticsData();
            return said.flagsCollection.isTextField &&
                said.label == name &&
                said.value == value;
          }),
          findsOne,
          reason: name,
        );
      }
      words.dispose();
    });
  }
}
