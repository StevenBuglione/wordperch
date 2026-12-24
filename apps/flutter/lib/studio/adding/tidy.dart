import '../front/books.dart';
import '../front/groups.dart';
import 'samples.dart';

class Side {
  const Side(this.name, this.count, this.books);
  final String name;
  final int count;
  final List<FrontBook> books;
}

class Fix {
  Fix(
    this.ask,
    this.sides,
    this.keeps,
    this.why, {
    this.person = true,
    this.guess = false,
  });
  final String ask, keeps, why;
  final List<Side> sides;
  final bool person, guess;
}

FrontBook _by(String title, String author) =>
    FrontBook(title, author, jacket: Jacket.missing);

final fixes = [
  Fix(
    'These look like one author',
    [
      Side('Fyodor Dostoyevsky', 3, [idiot]),
      Side('F. M. Dostoevsky', 1, [_by('Poor Folk', 'F. M. Dostoevsky')]),
    ],
    'Fyodor Dostoyevsky',
    'Open Library has them as one person.',
  ),
  Fix(
    'These look like one author',
    [
      const Side('Jo Park', 2, [afterRain]),
      Side('J. Park', 1, [smallHours]),
    ],
    'Jo Park',
    'Only a guess. The initial fits, and nothing else says so.',
    guess: true,
  ),
  Fix(
    'These look like one series',
    [
      Side('The Harbour Novels', 5, harbourNovels.front),
      Side('Harbour Novels (Linden)', 1, [crossing]),
    ],
    'The Harbour Novels',
    'Same author, and book 4 is missing from the first.',
    person: false,
  ),
];
List<Fix> doubled({required bool people}) => [
  for (final fix in fixes)
    if (fix.person == people) fix,
];

String tidyNote({required bool people}) {
  final count = doubled(people: people).length + (people ? spelling.length : 0);
  if (people) return '$count names to look at';
  return count == 1 ? '1 series looks doubled' : '$count series look doubled';
}

const spelling = [
  ('Emile Zola', 'Émile Zola'),
  ('Tolstoy, Leo', 'Leo Tolstoy'),
  ('Charlotte Bronte', 'Charlotte Brontë'),
  ('TWAIN, MARK', 'Mark Twain'),
];
