import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/model_usage.dart';

UsageSummary usage(List<(int, bool)> costs, {int unpriced = 0}) => UsageSummary(
  wire.UsageSummary.fromJson({
    'unpriced': unpriced,
    'costs': [
      for (final (amount, estimated) in costs)
        {'currency': 'USD', 'amount': amount, 'estimated': estimated},
    ],
  }),
);

void main() {
  test('usage names a cost only when something was paid', () {
    expect(usage([(0, false)], unpriced: 8).paid, isNull);
    expect(usage([]).paid, isNull);
    expect(usage([(1250000, false), (0, true)]).paid, r'$1.25');
    expect(usage([(1250000, true)]).paid, r'About $1.25');
  });

  test('the full reported cost still has every line', () {
    expect(usage([(0, false)]).reported, r'$0.00');
  });
}
