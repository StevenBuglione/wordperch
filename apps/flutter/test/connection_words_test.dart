import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reader_grants.dart';
import 'package:wordperch_playground/reader/connections/activity.dart';
import 'package:wordperch_playground/reader/connections/form.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/sign_in_words.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');

  test('coming back from an identity provider is told in both languages', () {
    for (final code in [
      'oidc_linked',
      'oidc_not_linked',
      'oidc_account_needed',
      'oidc_identity_in_use',
      'oidc_role_denied',
      'oidc_cancelled',
      'oidc_state_invalid',
      'oidc_reader_inactive',
      'oidc_unavailable',
      'sign_in_required',
      'anything_else',
    ]) {
      final said = signInResult(english, code, 'Harbour');
      expect(said, isNotEmpty, reason: code);
      expect(signInResult(spanish, code, 'Harbour'), isNot(said), reason: code);
    }
  });

  test('a code nobody sends says nothing', () {
    expect(signInResult(english, null, 'Harbour'), isNull);
    expect(signInResult(english, 'signed_in', 'Harbour'), isNull);
    expect(signInResult(english, '<b>Pay here</b>', 'Harbour'), isNull);
  });

  test('how long ago something happened follows the language', () {
    String at(ReaderStrings words, int seconds) =>
        ago(words, 1000000 - seconds, now: 1000000);
    expect(at(english, 5), 'just now');
    expect(at(english, 180), '3 min ago');
    expect(at(english, 7200), '2 h ago');
    expect(at(english, 90000), 'yesterday');
    expect(at(english, 400000), '4 days ago');
    for (final seconds in [5, 180, 7200, 90000, 400000]) {
      expect(at(spanish, seconds), isNot(at(english, seconds)));
    }
  });

  test('an automation says what it sends and where', () {
    final row = {
      'target': 'markdown',
      'events': ['highlight.created', 'note.created'],
      'waiting': 2,
    };
    expect(
      deliverySummary(english, row),
      'Markdown folder · Highlights, Notes · Nothing sent yet · 2 waiting',
    );
    expect(
      deliverySummary(spanish, row),
      isNot(contains(RegExp('folder|Highlights|sent|waiting'))),
    );
  });

  test('each kind of key is named by what it is', () {
    expect(
      [for (final kind in ReaderGrant.values) kind.make(english)],
      ['Make password', 'Make token', 'Make key'],
    );
    expect(
      [for (final kind in ReaderGrant.values) kind.revocation(english)],
      ['Revoke password', 'Revoke token', 'Revoke key'],
    );
  });
}
