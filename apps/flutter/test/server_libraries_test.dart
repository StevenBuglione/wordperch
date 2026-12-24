import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/server_libraries.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';

import 'support/phone_tour.dart';
import 'support/server_inventory.dart';
import 'support/server_libraries.dart';

const _books = 'Correct a book’s details', _files = 'Files waiting to be added';

const _inside = {
  'Libraries: three that answer': [
    'Novels',
    'Novels › $_books',
    'Family books',
    _files,
  ],
  'Libraries: a folder first': [
    'Family books',
    'Family books › $_books',
    'Novels',
    _files,
  ],
  'Libraries: one with accounts of its own': ['Attic'],
  'Libraries: one needs attention': ['Attic'],
  'Libraries: the plugin is off': [
    'Family books',
    'Family books › $_books',
    _files,
  ],
  'Libraries: one is paused': ['Family books'],
};

const _said = {
  'Add Kavita': ['Kavita', 'Books from a Kavita server'],
  'Connect Kavita': [
    'Kavita',
    'Kavita becomes your main library, listed first.',
  ],
  'Add Stump': ['Stump', 'Books from a Stump server'],
  'Add WordPerch': ['Your own files', 'Upload them here'],
  'Add Read-only folder': [
    'A folder on your server',
    'Only read, never changed',
  ],
  'Kavita · 258 books': ['Kavita', '258 books'],
  'Kavita is turned off · 258 books': ['Kavita is turned off', 'Kavita'],
  'WordPerch · 214 books': ['Your own files', '214 books'],
  'WordPerch · Paused · 214 books': ['Your own files', 'Paused', '214 books'],
  'Read-only folder · 812 books': [
    'A folder on your server, only read',
    '812 books',
  ],
  'Stump · 42 books': ['Books from a Stump server', '42 books'],
  'Stump · Needs attention': ['Attic needs attention'],
  'Personal accounts · 1 linked': ['Readers with their own account there', '1'],
  'Personal accounts · 0 linked': ['Readers with their own account there', '0'],
  'Check the connection and provider in Plugins. Your notes and reading positions are safe.': [
    'Check its connection and its plugin. Everyone’s notes and places are safe.',
    'See plugins',
  ],
  'Loans last 21 days and can be renewed once. Borrowers read on this server without downloading. Turning this off ends all loans immediately. Borrowers keep their notes and places.': [
    'For 21 days, renewed once. They’re read on this server, never downloaded. Turning this off ends every loan at once, and notes and places stay.',
  ],
  'Start your library': ['No books yet'],
  'Choose WordPerch to upload books, or connect a folder or library server.': [
    'Choose where your books come from.',
  ],
  'Replace Kavita': ['Move to another Kavita'],
  'Review new library': ['Move to another Kavita'],
  'Review the new connection first. Your current library stays active during review.':
      ['You check the new one first. Until then, everything stays as it is.'],
  'Review duplicates': ['Books you have twice'],
  'Review inbox': [_files],
  'Scan now': ['Look for new books'],
  'Edit book details': [_books],
  'Restore file metadata': ['Use the file’s own details'],
  'Disable': ['Show its books to readers'],
  'Enable': ['Show its books to readers'],
  'Remove': ['Remove this library'],
  '89 KB': ['91 KB'],
};

const _onlyOpenedOrClosedAPart = {
  'More',
  'Close',
  'Close inbox',
  'Hide books',
  'Connection details',
};

const _did = {
  'Add Kavita': ('Add, Kavita', 'Add Kavita'),
  'Add Stump': ('Add, Stump', 'Add Stump'),
  'Add WordPerch': ('Add, Your own files', 'Your own files'),
  'Add Read-only folder': ('Add, A folder on your server', 'Which folder?'),
  'Review duplicates': ('Books you have twice', 'Review duplicates'),
  'Review inbox': (_files, _files),
  'Choose books': ('Choose books', _files),
  'Review new library': ('Move to another Kavita', 'Replace Kavita'),
  'Edit book details': (_books, _books),
  'Restore file metadata': (
    'Use the file’s own details',
    'Use the file’s own details?',
  ),
  'Scan now': ('Look for new books', null),
  'Disable': ('Show its books to readers', null),
  'Enable': ('Show its books to readers', null),
  'Move up': ('Move up', null),
  'Remove': ('Remove this library', 'Remove %s?'),
  'Family books': ('Family books', 'Family books'),
  'Novels': ('Novels', 'Novels'),
  'Attic': ('Attic', 'Attic'),
};

const _firstKavita = {
  'Add Kavita': ('Add, Kavita', 'Connect Kavita'),
  'Connect Kavita': ('Add, Kavita', 'Connect Kavita'),
};

PageInventory _before(String name) => PageInventory.fromJson(
  (jsonDecode(File('test/fixtures/server_page_before.json').readAsStringSync())
          as Json)[name]
      as Json,
);

ServerScenario _named(String name) =>
    libraryScenarios.singleWhere((one) => one.name == 'Libraries: $name');

Json _alerts(String id) => {
  'alerts': [
    {
      'id': 'library_silent:$id',
      'kind': 'library_silent',
      'since': 1767214800,
      'name': 'Any',
      'action': 'open_libraries',
    },
  ],
  'setAside': <Object>[],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scenario in libraryScenarios) {
    testWidgets('Libraries keeps what it said and did: ${scenario.name}', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      final before = _before(scenario.name);
      final inside = _inside[scenario.name] ?? const [];
      final did = {
        ..._did,
        if (before.actions.containsKey('Connect Kavita')) ..._firstKavita,
      };
      final now = await scenario
          .within(inside)
          .read(
            tester,
            only: {
              for (final name in before.actions.keys) did[name]?.$1 ?? name,
            },
          );
      expect(
        now.facts,
        containsAll({
          for (final fact in before.facts.difference(_onlyOpenedOrClosedAPart))
            ...(_said[fact] ?? [fact]),
        }),
      );
      for (final MapEntry(key: name, value: old) in before.actions.entries) {
        if (_onlyOpenedOrClosedAPart.contains(name)) continue;
        final (newName, opens) = did[name] ?? (name, old.opens);
        final after = now.actions[newName];
        expect(after?.calls, old.calls, reason: name);
        expect(
          after?.opens,
          (opens ?? inside.first).replaceFirst(
            '%s',
            inside.isEmpty ? '' : inside.first,
          ),
          reason: name,
        );
      }
      semantics.dispose();
    });
  }

  Future<void> visit(
    WidgetTester tester,
    ServerScenario scenario,
    Future<void> Function(PhoneTour tour) body, {
    Map<String, Object> more = const {},
  }) => PhoneTour.run(
    tester,
    body,
    screen: const Size(402, 2400),
    path: scenario.path,
    replies: {...scenario.replies, ...more},
  );

  testWidgets('a library that answers no more keeps its last known number', (
    tester,
  ) async {
    await visit(
      tester,
      _named('three that answer'),
      more: {'GET admin/alerts': _alerts('kavita')},
      (tour) async {
        expect(find.text('1,284 books'), findsOneWidget);
        expect(find.text('From 3 libraries'), findsOneWidget);
        expect(
          find.text('258 of them in Kavita, when it last answered.'),
          findsOneWidget,
        );
        expect(find.text('Kavita isn’t answering'), findsOneWidget);
        expect(find.text('Not answering'), findsOneWidget);
        expect(find.text('258 books'), findsNothing);
      },
    );
  });

  testWidgets('a folder the server can’t read is not said to be silent', (
    tester,
  ) async {
    await visit(
      tester,
      _named('three that answer'),
      more: {'GET admin/alerts': _alerts('member-novels')},
      (tour) async {
        expect(find.text('The server can’t read Novels'), findsOneWidget);
        expect(find.textContaining('isn’t answering'), findsNothing);
        expect(find.text('See plugins'), findsNothing);
      },
    );
  });

  testWidgets('a library without a known number adds none', (tester) async {
    await visit(tester, _named('one needs attention'), (tour) async {
      expect(find.text('From 1 library'), findsOneWidget);
      await tour.tap('Attic');
      expect(find.textContaining('when it last answered'), findsNothing);
      expect(find.textContaining(RegExp(r'\d books?')), findsNothing);
    });
  });

  testWidgets('the first Kavita becomes the main library', (tester) async {
    await visit(
      tester,
      _named('nothing yet'),
      more: {'POST admin/connection': <String, Object>{}},
      (tour) async {
        expect(find.text('Kavita'), findsOneWidget);
        expect(find.text('Connect Kavita'), findsNothing);
        expect(find.text('Move to another Kavita'), findsNothing);
        expect(
          find.text('Kavita becomes your main library, listed first.'),
          findsOneWidget,
        );
        await tour.tap('Kavita');
        expect(find.text('Connect Kavita'), findsOneWidget);
        expect(find.text('Library name'), findsNothing);
      },
    );
  });

  testWidgets('with a main library, Kavita adds another one', (tester) async {
    await visit(tester, _named('three that answer'), (tour) async {
      expect(find.text('Connect Kavita'), findsNothing);
      expect(find.text('Move to another Kavita'), findsOneWidget);
      expect(
        find.text('Kavita becomes your main library, listed first.'),
        findsNothing,
      );
      await tester.tap(
        find.widgetWithText(SettingsLine, 'Books from a Kavita server'),
      );
      await tour.settle();
      expect(find.text('Add Kavita'), findsOneWidget);
      expect(find.text('Library name'), findsOneWidget);
    });
  });

  testWidgets('each library shows where it is', (tester) async {
    await visit(tester, _named('three that answer'), (tour) async {
      await tester.tap(find.widgetWithText(SettingsLine, '258 books'));
      await tour.settle();
      expect(find.text('https://kavita.example.test'), findsOneWidget);
      expect(find.text('Remove this library'), findsNothing);
      await tour.tap('Back');
      await tour.tap('Novels');
      expect(find.text('Folder'), findsOneWidget);
      expect(find.text('novels'), findsOneWidget);
      await tour.tap('Look for new books');
      expect(find.text('Books found: 1'), findsOneWidget);
      expect(find.text('New or changed: 1'), findsOneWidget);
    });
  });

  test('paused libraries and unknown numbers stay out of the total', () {
    final all = ServerLibrary.all({
      'libraries': [
        {'id': 'a', 'name': 'A', 'kind': 'managed', 'books': 3},
        {
          'id': 'b',
          'name': 'B',
          'kind': 'managed',
          'books': 5,
          'state': 'disabled',
        },
        {'id': 'c', 'name': 'C', 'kind': 'Stump'},
      ],
    }, const {});
    final totals = LibraryTotals(all);
    expect(totals.books, 3);
    expect(totals.counted.map((one) => one.id), ['a']);
  });
}
