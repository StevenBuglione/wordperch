import '../data/api.dart';

/// Values for the connection sheet come from the reader's account catalog.
/// The server decides eligibility and credential type for each account.
class AiAccount {
  AiAccount(Json v)
    : id = v['provider'] as String,
      label = v['label'] as String,
      domain = v['domain'] as String,
      state = v['state'] as String,
      method = v['method'] as String? ?? 'device_code',
      reason = v['reason'] as String?,
      cost = v['cost'] as String?,
      privacy = v['dataHandling'] as String?,
      lastUsed = v['lastUsedAt'] as int?,
      harness = v['harness'] as String?,
      monogram = v['monogram'] as String?,
      tasks = (v['tasks'] as List? ?? const []).cast<String>() {
    if (!validProvider(id)) throw const ApiFailure(502, 'invalid_provider');
  }
  final String id, label, domain, state, method;
  final String? reason, cost, privacy, harness, monogram;
  final List<String> tasks;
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
  bool get canStart => available && (state != 'connected' || key);
  String get badge =>
      monogram ??
      switch (id) {
        'claude' => 'CL',
        'openrouter' => 'OR',
        _ => 'CG',
      };
  String get status => switch (state) {
    'connected' => 'Connected',
    'other_account' => 'A different account is connected',
    'needs_sign_in' => key ? 'Replace the key' : 'Sign in again',
    'signed_out' => 'Not connected',
    'not_for_you' => reason ?? 'Not available to this reader',
    _ => 'Unavailable',
  };
  String get action => key
      ? (state == 'needs_sign_in' ? 'Replace key' : 'Add key')
      : (state == 'needs_sign_in' ? 'Sign in again' : 'Sign in');
  String get disconnect => key
      ? 'Remove key'
      : method == 'paste_code'
      ? 'Sign out'
      : 'Disconnect';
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

bool validProvider(String v) => RegExp(r'^[a-z0-9-]{1,40}$').hasMatch(v);

Iterable<AiAccount> chatAccounts(List<AiAccount> accounts) sync* {
  for (final ids in const [
    {'claude'},
    {'chatgpt', 'codex', 'openai'},
    {'openrouter'},
  ]) {
    yield* accounts.where((a) => ids.contains(a.id));
  }
}

/// A handoff is used once by the confirmation sheet. Its reference must
/// never appear in browser history, route arguments, storage or diagnostics.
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
  SignInOffer(Json v)
    : flow = v['flow'] as String,
      domain = v['domain'] as String,
      code = v['userCode'] as String?,
      expires = v['expiresAt'] as int,
      page = Uri.parse(v['authorizeUrl'] as String);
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
