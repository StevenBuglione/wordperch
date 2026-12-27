import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_tour.dart';

const _book = <String, Object?>{
  'library': '',
  'progressPercent': 0,
  'coverPath': 'books/whale/cover',
};
const _own = {
  ..._book,
  'id': 'test',
  'title': 'The River Gate',
  'author': 'Mae Linden',
};
const _borrowed = {
  ..._book,
  'id': 'whale',
  'title': 'Moby Dick',
  'author': 'Herman Melville',
  'loan': {
    'id': 'loan',
    'lender': 'Nora',
    'dueAt': 1800156976,
    'canRenew': true,
  },
};
const _home = {
  'readerName': 'Sam',
  'canRead': true,
  'featured': _own,
  'books': <Object>[],
  'notes': <Object>[],
  'upNext': <Object>[],
  'reading': <Object>[],
  'shelves': [
    {
      'id': 'borrowed',
      'title': 'Borrowed',
      'books': [_borrowed],
    },
  ],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen, told) in [
    ('a phone', const Size(402, 874), 'Nora, until Jan 16'),
    ('a computer', const Size(1440, 900), 'Nora, until Jan 16'),
    ('a TV', const Size(1920, 1080), 'Borrowed from Nora until Sat, Jan 16'),
  ]) {
    testWidgets('Home says who lent a book and until when, on $name', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          expect(find.text(told), findsOneWidget);
        },
        screen: screen,
        tv: screen.width == 1920,
        replies: {
          'home': _home,
          'display/home': {..._home, 'featured': null},
        },
      );
    }, variant: const TargetPlatformVariant({TargetPlatform.iOS}));
  }
}
