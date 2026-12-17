import 'vault.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'decode.dart';
import '../domain/ai_account.dart';
export '../domain/ai_account.dart';

class AccountList {
  AccountList(
    this.all,
    this.personal,
    this.freeOnly, {
    this.retired = const [],
  });
  final List<VaultEntry> retired;
  final List<AiAccount> all;
  final bool personal;
  final bool? freeOnly;
  AiAccount? find(String id) => all.where((a) => a.id == id).firstOrNull;
}

/// Only the WordPerch server owns sign-in state. A display can read the
/// roster and request a phone handoff, never read or submit a credential.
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
      } catch (_) {
        /* Do not assume a billing mode until the server confirms it. */
      }
    }
    List<VaultEntry> retired = const [];
    if (withVault) {
      try {
        final vault = await ReaderVault(api, reader).list();
        retired = vault.retired(data.connections);
      } catch (_) {
        /* Older servers do not have a vault. Keep the offered roster. */
      }
    }
    return AccountList(
      all,
      !api.isDisplay && data.signInHere,
      freeOnly,
      retired: retired,
    );
  }

  Future<bool> connected(String id) async => (await roster()).connections.any(
    (row) =>
        row.provider == id && row.state == wire.AiConnectionState.connected,
  );

  Future<Reply> _request(
    Operation op,
    AiAccount a, {
    String? surface,
    String? flow,
    Json? body,
  }) async {
    if (api.isDisplay && op != Operation.startAiHandoff) {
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

  Future<({Uri url, int expires})> handoff(AiAccount a, String surface) async {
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
    return (url: url, expires: data.expiresAt);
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

  Future<bool> disconnect(AiAccount a) async {
    final result = (await _request(
      Operation.disconnectAiProvider,
      a,
    )).decode(wire.AiDisconnected.fromJson);
    return result.provider == a.id && result.removed;
  }
}
