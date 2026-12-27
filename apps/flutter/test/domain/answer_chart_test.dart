import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/answer_chart.dart';

void main() {
  test('a share keeps the space it was written with', () {
    final spanish = chartRows('Leído: 24 %\nPor leer: 76 %', named: true)!;
    expect([for (final row in spanish) row.value], ['24\u00a0%', '76\u00a0%']);
    final english = chartRows('Read: 24%\nLeft: 76%', named: true)!;
    expect([for (final row in english) row.value], ['24%', '76%']);
  });

  test('numbers are measured the way each language writes them', () {
    final rows = chartRows(
      'A: 12,5\nB: 1.234,5\nC: 1.234.567\nD: 1,234\nE: 12.5\nF: 1,234.5',
      named: true,
    )!;
    expect(
      [for (final row in rows) row.amount],
      [12.5, 1234.5, 1234567, 1234, 12.5, 1234.5],
    );
  });
}
