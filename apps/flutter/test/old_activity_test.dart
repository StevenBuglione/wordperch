import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/model_usage.dart';
import 'package:wordperch_playground/domain/reading_models.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/intelligence/usage_words.dart';

void main() {
  test('Activity saved while Ollama was supported still names it', () {
    final receipt = ModelReceipt(
      wire.ModelReceipt.fromJson(const {
        'id': 'r1',
        'task': 'explain',
        'model': 'qwen2.5:3b',
        'provider': 'ollama',
        'destination': 'local',
        'state': 'completed',
        'charge': 'none',
        'time': 1765000000,
      }),
    );
    expect(receipt.providerLabel(const ReaderStrings('en')), 'Ollama');
    expect(receipt.payment(const ReaderStrings('en')), 'No charge');
  });

  test('A local model from an old server is never offered', () {
    final old = ReadingModel(
      wire.ModelOption.fromJson({
        'id': 'local:one',
        'label': 'One',
        'service': 'Ollama',
        'destination': 'local',
        'billing': 'local',
        'status': 'ready',
        'tasks': readingTasks.toList(),
      }),
    );
    expect(old.usable, isFalse);
  });
}
