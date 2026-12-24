import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/home_rows.dart';

void main() {
  List<String> order(HomeRows rows, {required bool phone}) =>
      rows.arranged(phone: phone).layout.toList();

  List<String> phone(HomeRows rows) =>
      rows.arranged(phone: true).phoneLayout.toList();

  test('a phone puts what fits this moment before the rest', () {
    final rows = HomeRows.read(null);
    expect(phone(rows), [
      'catchup',
      'series',
      'upnext',
      'personal',
      'borrowed',
      'short',
      'highlight',
      'also',
      'authors',
      'because',
      'lead',
      'season',
      'recent',
      'shelf',
      'week',
    ]);
    expect(order(rows, phone: false), rows.layout);
  });

  test('hiding a row leaves the phone order alone', () {
    final rows = HomeRows.read(null).show('recent', false);
    expect(order(rows, phone: true).first, 'catchup');
    expect(order(rows, phone: true), isNot(contains('recent')));
    final hidden = HomeRows.read(null).show('catchup', false);
    expect(order(hidden, phone: true), isNot(contains('catchup')));
    expect(
      phone(HomeRows.read(null).show('upnext', false)),
      allOf(contains('personal'), isNot(contains('upnext'))),
    );
  });

  test('an order someone chose is kept', () {
    final rows = HomeRows.read(null).first('recent');
    expect(order(rows, phone: true), rows.layout);
    expect(phone(rows).first, 'recent');
  });
}
