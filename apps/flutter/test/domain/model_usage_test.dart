import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/model_usage.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/intelligence/usage_words.dart';

const _en = ReaderStrings('en');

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
    expect(usage([(0, false)], unpriced: 8).paid(_en), isNull);
    expect(usage([]).paid(_en), isNull);
    expect(usage([(1250000, false), (0, true)]).paid(_en), r'$1.25');
    expect(usage([(1250000, true)]).paid(_en), r'About $1.25');
  });

  test('the full reported cost still has every line', () {
    expect(usage([(0, false)]).reported(_en), r'$0.00');
  });

  test('a limit is told by the window it belongs to', () {
    String? note(ReaderStrings w, int day, int month) => UsageSummary(
      wire.UsageSummary.fromJson({
        'day': day,
        'month': month,
        'limits': {'daily': 20, 'monthly': 100},
      }),
    ).limitNote(w);
    const es = ReaderStrings('es');
    expect(note(_en, 3, 40), isNull);
    expect(
      note(_en, 20, 40),
      'You’ve used 20 AI requests in the last 24 hours. Your books, notes and sources still work.',
    );
    expect(
      note(_en, 16, 95),
      'You’ve used 95 of 100 AI requests for the last 30 days.',
    );
    expect(note(es, 16, 40), es.aiUsageDayNear(16, 20));
  });

  test('a cost too small to write is told as less than the least', () {
    expect(receiptCost(_en, 10, 'USD'), r'less than $0.0001');
    expect(receiptCost(_en, 250, 'USD'), r'$0.0003');
  });

  test('a reading aloud tells the book, the amount, the service and who pays', () {
    ModelReceipt read({String payer = 'OWNER', String name = 'Voices'}) =>
        ModelReceipt(
          wire.ModelReceipt.fromJson({
            'id': 'r1',
            'task': 'read_aloud',
            'model': name,
            'destination': 'voices.example.org',
            'state': 'completed',
            'time': 1765000000,
            'charge': payer == 'NOBODY' ? 'none' : 'unknown',
            'aloud': {
              'book': 'The River Gate',
              'characters': 38200,
              'until': 1765002520,
              'paidBy': payer,
            },
          }),
        );
    expect(
      read().line(_en, true),
      'The River Gate · 38,200 characters · 42 min · Voices · voices.example.org · Paid by your server’s owner · Cost unknown',
    );
    expect(
      read(payer: 'NOBODY', name: 'voices.example.org').line(_en, false),
      'The River Gate · 38,200 characters · 42 min · voices.example.org',
    );
    expect(
      read(payer: 'READER').line(const ReaderStrings('es'), true),
      'The River Gate · 38.200 caracteres · 42 min · Voices · voices.example.org · Lo pagas tú · Coste desconocido',
    );
    expect(read().last, 1765002520);
    expect(read().uncertain, isFalse);
  });
}
