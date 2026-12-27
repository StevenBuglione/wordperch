import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/ai_account.dart';
import 'package:wordperch_playground/reader/intelligence/problem_words.dart';

AiAccount account(
  String id, {
  List<String> tasks = const [],
  String? manage,
  bool? agreed,
}) => AiAccount(
  wire.AiConnection(
    provider: id,
    label: 'Sample',
    domain: 'accounts.example.com',
    state: wire.AiConnectionState.signedOut,
    method: wire.AiConnectionMethod.pasteCode,
    tasks: tasks,
    disclosure: agreed == null
        ? null
        : wire.AiDisclosure(
            version: 'v',
            adultsOnly: true,
            points: const ['Sample keeps your prompts.'],
            manage: manage,
            agreed: agreed,
          ),
  ),
);

void main() {
  test('a plugin’s account can be connected from a chat if it can answer', () {
    final accounts = [
      account('p0123', tasks: ['ask', 'explain']),
      account('p4567', tasks: ['explain']),
      account('openrouter', tasks: ['ask']),
      account('claude', tasks: ['ask']),
    ];
    expect(chatAccounts(accounts).map((a) => a.id), [
      'claude',
      'openrouter',
      'p0123',
    ]);
  });

  test('a plugin’s account is marked with its own name', () {
    expect(account('p0123').badge, 'SA');
    expect(account('codex').badge, 'CG');
  });

  test('only a secure address is offered for removing access', () {
    expect(account('p0123', agreed: false).manageAt, isNull);
    for (final page in ['http://example.com/', 'javascript:alert(1)', 'x']) {
      expect(account('p0123', agreed: false, manage: page).manageAt, isNull);
    }
    expect(
      account(
        'p0123',
        agreed: false,
        manage: 'https://example.com/connections',
      ).manageAt?.host,
      'example.com',
    );
  });

  test('a refusal for want of an agreement says what to do', () {
    expect(
      aiProblem('provider_agreement_required'),
      contains('agree to it in Settings'),
    );
    expect(
      aiProblem('provider_not_allowed'),
      contains('this answer was stopped. Try again'),
    );
    expect(aiProblem('provider_adults_only'), contains('18 or older'));
  });
}
