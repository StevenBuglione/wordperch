import '../../../data/browse.dart';
import '../../../domain/filing.dart';
import '../../../domain/letter_steps.dart';
import '../../../domain/person_name.dart';

class FiledGroups {
  FiledGroups._(this.items, this.letters);

  factory FiledGroups(List<CollectionRef> groups) {
    final all =
        [
          for (final (i, group) in groups.indexed)
            if (_filed(group) case final name)
              (group.letter ?? letterOf(name), name, i, group),
        ]..sort((a, b) {
          final letter = lettersInOrder(a.$1, b.$1);
          if (letter != 0) return letter;
          final name = a.$2.compareTo(b.$2);
          return name == 0 ? a.$3.compareTo(b.$3) : name;
        });
    return FiledGroups._([
      for (final one in all) one.$4,
    ], LetterSteps.of([for (final one in all) one.$1]));
  }

  final List<CollectionRef> items;
  final LetterSteps letters;

  static String _filed(CollectionRef group) => switch (group.type) {
    GroupType.author => PersonName.of(
      group.name,
      sort: group.sortName,
    ).filed.toLowerCase(),
    GroupType.series => filedTitle(group.name),
  };
}
