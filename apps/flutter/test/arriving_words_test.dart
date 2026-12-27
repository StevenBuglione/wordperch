import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show Arriving;
import 'package:wordperch_playground/data/arrival.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_notice.dart';

void main() {
  const words = ReaderStrings('en');
  String title(Arriving state, [List<String> from = const []]) =>
      arrivingTitle(words, Arrival(state, from: from));

  test('an only library is yours, and one of several is named', () {
    expect(title(Arriving.slow), 'Your library is slow to answer');
    expect(title(Arriving.slow, ['North']), 'North is slow to answer');
    expect(
      title(Arriving.slow, ['North', 'South']),
      'North and South are slow to answer',
    );
    expect(
      title(Arriving.slow, ['North', 'South', 'West']),
      'Some libraries are slow to answer',
    );
    expect(title(Arriving.loading, ['North']), 'Loading books from North');
    expect(title(Arriving.failed, ['North']), 'Books from North didn’t load');
  });

  test('two answers that say the same are equal', () {
    expect(
      Arrival.of(Arriving.slow, ['North'], null),
      Arrival.of(Arriving.slow, ['North'], null),
    );
    expect(
      Arrival.of(Arriving.slow, ['North'], null),
      isNot(Arrival.of(Arriving.slow, ['South'], null)),
    );
    expect(Arrival.of(null, ['North'], null), isNull);
    expect(
      Arrival.of(Arriving.slow, ['North'], true),
      isNot(Arrival.of(Arriving.slow, ['North'], false)),
    );
  });
}
