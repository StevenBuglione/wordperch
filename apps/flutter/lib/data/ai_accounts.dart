import '../domain/ai_account.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'decode.dart';
import 'vault.dart';

export '../domain/ai_account.dart';

class AccountList {
  AccountList(
    this.all,
    this.personal,
    this.freeOnly, {
    this.retired = const [],
    this.unresolved = const [],
  });
  final List<VaultEntry> retired;
  final List<wire.AiUnresolved> unresolved;
  final List<AiAccount> all;
  final bool personal;
  final bool? freeOnly;
  AiAccount? find(String id) => all.where((a) => a.id == id).firstOrNull;
}

class AiAccounts {
  const AiAccounts(this.api, this.reader);
  final Api api;
  final String reader;
  Future<wire.AiConnections> roster() =>
      ApiCalls(api).listAiConnections(reader: reader);
  Future<AccountList> list({bool withVault = false}) async {
    final data = await roster();
    final all = data.connections.map(AiAccount.new).toList();
    bool? freeOnly;
    if (all.any((a) => a.id == 'openrouter')) {
      try {
        final state = await ApiCalls(api).readerIntelligence(reader: reader);
        freeOnly = state.settings!.openRouterFreeOnly;
      } on Object catch (_) {}
    }
    List<VaultEntry> retired = const [];
    if (withVault) {
      try {
        final vault = await ReaderVault(api, reader).list();
        retired = vault.retired(data.connections);
      } on Object catch (_) {}
    }
    return AccountList(
      all,
      !api.isDisplay && data.signInHere,
      freeOnly,
      retired: retired,
      unresolved: api.isDisplay ? const [] : data.unresolved ?? const [],
    );
  }

  Future<bool> connected(String id) async => (await roster()).connections.any(
    (row) =>
        row.provider == id && row.state == wire.AiConnectionState.connected,
  );

  static const _onTv = {Operation.startAiHandoff, Operation.aiHandoffProgress};

  Future<Reply> _request(
    Operation op,
    AiAccount a, {
    String? surface,
    String? flow,
    Json? body,
  }) async {
    if (api.isDisplay && !_onTv.contains(op)) {
      throw const ApiFailure(403, 'reader_required');
    }
    if (!a.available) throw const ApiFailure(403, 'ai_unavailable');
    return api.call(
      op,
      reader: reader,
      path: {'provider': a.id, 'flow': ?flow},
      body: body,
      surface: surface,
    );
  }

  Future<void> agree(AiAccount a, wire.AiDisclosure shown) async {
    await _request(
      Operation.agreeToAiDisclosure,
      a,
      body: wire.AiAgreement(
        version: shown.version,
        adult: shown.adultsOnly ? true : null,
      ).toJson(),
    );
  }

  Future<void> answer(
    AiAccount a,
    wire.AiQuestion shown, {
    required bool choice,
  }) async {
    await _request(
      Operation.answerAiQuestion,
      a,
      body: wire.AiAnswer(version: shown.version, choice: choice).toJson(),
    );
  }

  Future<AiAccount?> read(String id) async => (await roster()).connections
      .where((row) => row.provider == id)
      .map(AiAccount.new)
      .firstOrNull;

  Future<SignInOffer> begin(
    AiAccount a,
    String surface, {
    String? reference,
  }) async {
    if (!a.canStart) throw const ApiFailure(403, 'ai_unavailable');
    final reply = reference == null
        ? await _request(Operation.beginAiSignIn, a, surface: surface)
        : await _request(
            Operation.redeemAiHandoff,
            a,
            surface: surface,
            body: wire.AiHandoffRedeem(reference: reference).toJson(),
          );
    return SignInOffer(reply.decode(wire.AiSignInStarted.fromJson));
  }

  Future<({Uri url, int expires, String reference})> handoff(
    AiAccount a,
    String surface,
  ) async {
    if (!a.canStart) throw const ApiFailure(403, 'ai_unavailable');
    final data = (await _request(
      Operation.startAiHandoff,
      a,
      surface: api.isDisplay ? 'tv' : surface,
    )).decode(wire.AiHandoff.fromJson);
    final url = api.server.replace(
      pathSegments: [
        ...api.server.pathSegments.where((s) => s.isNotEmpty),
        'reader',
        '',
      ],
      queryParameters: {'connect': a.id, 'handoff': data.reference},
    );
    if (SignInLink.read(url) == null) {
      throw const ApiFailure(502, 'invalid_handoff');
    }
    return (url: url, expires: data.expiresAt, reference: data.reference);
  }

  Future<String> handed(AiAccount a, String reference) async {
    try {
      final state = (await _request(
        Operation.aiHandoffProgress,
        a,
        body: wire.AiHandoffRedeem(reference: reference).toJson(),
      )).decode(wire.AiSignInProgress.fromJson).state;
      if (state != wire.AiSignInProgressState.waiting) return state.wire;
    } on ApiFailure catch (failure) {
      if (failure.status != 404 && failure.status != 405) rethrow;
    }
    return await connected(a.id) ? 'connected' : 'waiting';
  }

  Future<String> progress(AiAccount a, String flow) async => (await _request(
    Operation.aiSignInProgress,
    a,
    flow: flow,
  )).decode(wire.AiSignInProgress.fromJson).state.wire;
  Future<void> cancel(AiAccount a, String flow) async {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_required');
    await ApiCalls(
      api,
    ).cancelAiSignIn(reader: reader, provider: a.id, flow: flow);
  }

  Future<String> complete(
    AiAccount a,
    String flow,
    String surface,
    String code,
  ) async {
    final value = (await _request(
      Operation.completeAiSignIn,
      a,
      flow: flow,
      surface: surface,
      body: wire.AiCode(code: code).toJson(),
    )).decode(wire.AiAccount.fromJson);
    if (value.provider != a.id) {
      throw const ApiFailure(502, 'provider_mismatch');
    }
    return value.state.wire;
  }

  Future<wire.AiDisconnected> disconnect(AiAccount a) async {
    final result = (await _request(
      Operation.disconnectAiProvider,
      a,
    )).decode(wire.AiDisconnected.fromJson);
    if (result.provider != a.id) {
      throw const ApiFailure(502, 'provider_mismatch');
    }
    return result;
  }

  Future<void> settle(String provider) =>
      ApiCalls(api).settleAiAccess(reader: reader, provider: provider);
}
