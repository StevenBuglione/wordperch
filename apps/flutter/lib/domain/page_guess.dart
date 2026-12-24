import 'page_numbers.dart';

int? pageAt(PageNumbers? numbers, int section, {int offset = 0}) {
  if (numbers == null || section < 0 || section >= numbers.lengths.length) {
    return null;
  }
  final length = numbers.lengths[section];
  final share = length <= 0 ? 0.0 : (offset / length).clamp(0.0, 1.0);
  return numbers.numberOf((
    section: section,
    index: (share * numbers.pagesIn(section)).floor(),
  ));
}
