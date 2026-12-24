import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/home_rows.dart';

void main() {
  List<String> order(HomeRows rows, {required bool phone}) =>
      rows.arranged(phone: phone).layout.toList();

  test('a phone puts what changed right after the book being read', () {
    final rows = HomeRows.read(null);
    expect(order(rows, phone: true).take(3), ['catchup', 'also', 'lead']);
    expect(order(rows, phone: false), rows.layout);
  });

  test('hiding a row leaves the phone order alone', () {
    final rows = HomeRows.read(null).show('recent', false);
    expect(order(rows, phone: true).first, 'catchup');
    expect(order(rows, phone: true), isNot(contains('recent')));
    final hidden = HomeRows.read(null).show('catchup', false);
    expect(order(hidden, phone: true), isNot(contains('catchup')));
  });

  test('an order someone chose is kept', () {
    final rows = HomeRows.read(null).first('recent');
    expect(order(rows, phone: true), rows.layout);
  });
}
