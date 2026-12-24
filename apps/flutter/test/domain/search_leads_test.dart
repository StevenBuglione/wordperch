import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/search_leads.dart';

void main() {
  test('leads name each author once, the book being read first', () {
    expect(
      searchLeads(['Mae Linden', null, 'Ada Wren', 'mae linden', ' ', 'Kim']),
      ['Mae Linden', 'Ada Wren', 'Kim'],
    );
  });

  test('leads never repeat a recent search and stay few', () {
    expect(searchLeads(['A', 'B', 'C', 'D', 'E', 'F'], recent: ['b']), [
      'A',
      'C',
      'D',
      'E',
    ]);
    expect(searchLeads(const []), isEmpty);
  });
}
