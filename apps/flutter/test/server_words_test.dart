import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/admin/feedback.dart';
import 'package:wordperch_playground/reader/admin/jobs.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/plugin_grants.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');

  void bothLanguages(
    Iterable<String> codes,
    String? Function(ReaderStrings words, String code) said,
  ) {
    for (final code in codes) {
      expect(said(english, code), isNotEmpty, reason: code);
      expect(said(english, code), isNot(code), reason: code);
      expect(said(spanish, code), isNot(said(english, code)), reason: code);
    }
  }

  test('what a job is doing and can do is said in both languages', () {
    bothLanguages([
      'done',
      'queued',
      'waiting',
      'starting',
      'running',
      'paused',
      'failed',
      'cancelled',
    ], jobState);
    bothLanguages([
      'pause',
      'resume',
      'cancel',
      'retry',
      'up',
      'down',
    ], jobAction);
    expect(jobState(english, ''), isNull);
  });

  test('what a message to the owner is about is said in both languages', () {
    bothLanguages(['problem', 'book'], feedbackKind);
    expect(feedbackKind(spanish, 'idea'), 'Idea');
  });

  test('what a reader may do is said in both languages', () {
    bothLanguages(accessRights, accessRightName);
  });

  test('what a plugin asks for and does is said in both languages', () {
    bothLanguages([
      'library:read',
      'library:provide',
      'library:write',
      'storage',
      'text:read',
      'folders:read',
      'network:service',
      'network:books.example',
      'events:book.finished',
      'events:chapter.completed',
      'events:highlight.created',
      'events:note.created',
      'events:quiz.completed',
      'events:book.added',
    ], pluginMay);
    bothLanguages([
      'RUNNING',
      'AWAITING_APPROVAL',
      'NEEDS_SETTINGS',
      'DISABLED',
      'FAILED',
      'INVALID',
    ], pluginState);
  });

  test('a cost and a count of requests read as sentences', () {
    expect(
      price(english, {'currency': 'USD', 'amount': 20000, 'estimated': true}),
      'About 0.02 USD',
    );
    expect(
      price(spanish, {'currency': 'USD', 'amount': 20000, 'estimated': true}),
      'Alrededor de 0.02 USD',
    );
    expect(usageLabel(english, {'month': 1}), '1 request in 30 days');
    expect(
      usageLabel(english, {
        'month': 4,
        'limits': {'monthly': 100},
      }),
      '4 of 100 requests in 30 days',
    );
  });
}
