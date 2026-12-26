String importReport(Map<String, dynamic> data) {
  int count(String key) => data[key] as int? ?? 0;
  final added = <String>[];
  void put(int number, String one, [String? plural]) {
    if (number > 0) {
      added.add('$number ${number == 1 ? one : plural ?? '${one}s'}');
    }
  }

  put(count('notes'), 'note');
  put(count('pages'), 'notebook page');
  put(count('bookmarks'), 'bookmark');
  put(count('places'), 'place');
  put(count('marks') + count('ratings'), 'mark');
  put(count('chapters'), 'chapter');
  put(count('finishes'), 'finish', 'finishes');
  if (count('readingTime') > 0) added.add('your reading time');
  if (count('goals') > 0) added.add('your goals');
  put(count('shelves'), 'shelf', 'shelves');
  put(count('helpers'), 'helper');
  final missing = (data['missingBooks'] as List? ?? []).cast<String>();
  final unplaced = (data['unplaced'] as List? ?? []).length;
  final already = count('alreadyHere');
  return [
    added.isEmpty
        ? 'Nothing new to put back.'
        : 'Put back ${added.join(', ')}.',
    if (already > 0) '$already already here, left as they were.',
    if (unplaced > 0)
      unplaced == 1
          ? 'One note’s passage isn’t in the book as it is now.'
          : '$unplaced notes’ passages aren’t in the book as it is now.',
    if (missing.isNotEmpty)
      '${missing.length} ${missing.length == 1 ? 'book is' : 'books are'} missing from this library, including ${missing.take(3).join(', ')}.',
  ].join(' ');
}
