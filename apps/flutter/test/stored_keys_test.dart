import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/vault.dart';
import 'package:wordperch_playground/reader/connections/credentials.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

VaultEntry kept(String kind, String provider, String title) {
  final list = VaultList(
    CredentialList.fromJson({
      'slots': <Object>[],
      'credentials': [
        {
          'handle': 'kept',
          'kind': kind,
          'provider': provider,
          'method': 'api_key',
          'title': title,
          'state': 'linked',
          'createdAt': 1,
          'updatedAt': 1,
        },
      ],
    }),
  );
  return list.kavita ?? list.retired(const []).single;
}

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');
  final names = {
    kept('library', 'kavita', 'Kavita account'): 'Cuenta de Kavita',
    kept('intelligence', 'openrouter', 'OpenRouter API key'):
        'Clave de API de OpenRouter',
    kept('intelligence', 'openai', 'OpenAI API key'): 'Clave de API de OpenAI',
    kept('intelligence', 'codex', 'ChatGPT sign-in'):
        'Inicio de sesión en ChatGPT',
  };

  test("a stored key is named in the reader's language", () {
    for (final MapEntry(key: entry, value: said) in names.entries) {
      expect(credentialTitle(english, entry), entry.title);
      expect(credentialTitle(spanish, entry), said);
    }
  });

  test('a service the app has no words for keeps the name it came with', () {
    final entry = kept('intelligence', 'later', 'Later key');
    expect(credentialTitle(spanish, entry), 'Later key');
  });
}
