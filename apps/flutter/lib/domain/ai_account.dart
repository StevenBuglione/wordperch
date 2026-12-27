import 'package:characters/characters.dart';

import '../data/api/models.g.dart' as wire;
import 'wire_values.dart';

class AiAccount {
  AiAccount(wire.AiConnection v)
    : id = v.provider,
      label = v.label,
      domain = v.domain,
      state = v.state.wire,
      method = v.method?.wire ?? 'device_code',
      reason = v.reason,
      cost = v.cost,
      privacy = v.dataHandling,
      lastUsed = v.lastUsedAt,
      harness = v.harness,
      monogram = v.monogram,
      disclosure = v.disclosure,
      question = v.question,
      manage = v.manage,
      history = v.history ?? const [],
      tasks = v.tasks ?? const [] {
    if (!validProvider(id)) throw const ApiFailure(502, 'invalid_provider');
  }
  final String id, label, domain, state, method;
  final String? reason, cost, privacy, harness, monogram, manage;
  final List<String> tasks;
  final List<wire.AiSignInEvent> history;
  final wire.AiDisclosure? disclosure;
  final wire.AiQuestion? question;
  final int? lastUsed;
  bool get key => method == 'api_key';
  bool get linked => state == 'connected' || state == 'other_account';
  bool get available =>
      const {
        'signed_out',
        'needs_sign_in',
        'other_account',
        'connected',
      }.contains(state) &&
      const {'device_code', 'paste_code', 'api_key'}.contains(method);
  bool get asks => question?.state == wire.AiQuestionState.waiting;
  Uri? get manageAt {
    return securePage(manage ?? disclosure?.manage);
  }

  Uri get accessPage => manageAt ?? Uri.https(domain);

  bool get canStart => available && (state != 'connected' || key);
  String get badge =>
      monogram ??
      switch (id) {
        'claude' => 'CL',
        'openrouter' => 'OR',
        'codex' || 'chatgpt' => 'CG',
        _ => label.trim().characters.take(2).toUpperCase().string,
      };
  String? chatCost(bool? freeOnly) {
    if (id != 'openrouter' || freeOnly == null) return cost;
    return freeOnly
        ? 'Free models · nothing is charged'
        : 'Billed to your own OpenRouter key, within the limits you set.';
  }

  String? chatPrivacy(bool? freeOnly) {
    if (id == 'codex' || id == 'chatgpt') {
      return 'Sends the passage you choose and your question to OpenAI.';
    }
    if (id != 'openrouter' || freeOnly == null) return privacy;
    return freeOnly
        ? 'Free models may keep and use what you send, including book passages.'
        : 'Zero-retention models only. Sends the passage you choose and your question to OpenRouter.';
  }
}

Uri? securePage(String? address) {
  final page = Uri.tryParse(address ?? '');
  return page != null && page.scheme == 'https' && page.host.isNotEmpty
      ? page
      : null;
}

bool validProvider(String v) => RegExp(r'^[a-z0-9-]{1,40}$').hasMatch(v);

Iterable<AiAccount> chatAccounts(List<AiAccount> accounts) sync* {
  const order = [
    {'claude'},
    {'chatgpt', 'codex', 'openai'},
    {'openrouter'},
  ];
  for (final ids in order) {
    yield* accounts.where((a) => ids.contains(a.id));
  }
  yield* accounts.where(
    (a) => a.tasks.contains('ask') && !order.any((ids) => ids.contains(a.id)),
  );
}

class SignInLink {
  const SignInLink(this.provider, this.reference);
  final String provider, reference;
  static SignInLink? read(Uri uri) {
    final id = uri.queryParameters['connect'],
        ref = uri.queryParameters['handoff'];
    if (id == null ||
        !validProvider(id) ||
        ref == null ||
        !RegExp(r'^[A-Za-z0-9_-]{16,128}$').hasMatch(ref)) {
      return null;
    }
    return SignInLink(id, ref);
  }
}

class SignInOffer {
  SignInOffer(wire.AiSignInStarted v)
    : flow = v.flow,
      domain = v.domain,
      code = v.userCode,
      expires = v.expiresAt,
      page = Uri.parse(v.authorizeUrl);
  final String flow, domain;
  final String? code;
  final int expires;
  final Uri page;
  bool get validPage =>
      page.scheme == 'https' &&
      page.userInfo.isEmpty &&
      page.host.isNotEmpty &&
      page.host == domain.toLowerCase() &&
      page.port == 443;
}
