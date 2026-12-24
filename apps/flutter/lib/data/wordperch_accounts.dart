import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'catalog.dart';
import 'passkey_native.dart'
    if (dart.library.js_interop) 'passkey_browser.dart';

class WordPerchAccounts {
  WordPerchAccounts(this._api) : _calls = ApiCalls(_api);
  final Api _api;
  bool get passkeys => supportsPasskeys(_api.server);

  Future<void> addPasskey(String password) async {
    final start = await _calls.beginPasskeyRegistration(
      body: wire.PasskeyPassword(password: password),
    );
    final proof = await usePasskey(_api.server, start.options, create: true);
    await _calls.savePasskey(
      body: wire.PasskeyFinish(ticket: start.ticket, credential: proof),
    );
  }

  Future<void> clearPasskeys(String password) =>
      _calls.clearPasskeys(body: wire.PasskeyPassword(password: password));

  Future<ReaderIdentity> passkeySignIn() async {
    final start = await _calls.beginPasskeySignIn();
    final proof = await usePasskey(_api.server, start.options, create: false);
    final reader = await _calls.signInWithPasskey(
      body: wire.PasskeyFinish(ticket: start.ticket, credential: proof),
    );
    return ReaderIdentity.fromJson(reader.toJson());
  }

  final ApiCalls _calls;

  Future<ReaderIdentity> signIn(String username, String password) async {
    final reader = await _calls.signInWordPerch(
      body: wire.AccountLogin(username: username.trim(), password: password),
    );
    return ReaderIdentity.fromJson(reader.toJson());
  }

  Future<String> invite(String username) async =>
      (await _invite(username: username)).code;

  Future<({String username, String code})> code(
    String readerId, {
    String? username,
  }) => _invite(username: username, readerId: readerId);

  Future<({String username, String code})> _invite({
    String? username,
    String? readerId,
  }) async {
    final made = await _calls.inviteAccount(
      body: wire.AccountInvitationRequest(
        username: username?.trim(),
        readerId: readerId,
      ),
    );
    return (username: made.username ?? username!.trim(), code: made.code);
  }

  Future<String> finish(String username, String password) async =>
      (await _calls.finishAccount(
        body: wire.AccountFinish(username: username.trim(), password: password),
      )).recoveryCode;

  Future<String> enroll(String username, String password, String code) async {
    final result = await _calls.enrollAccount(
      body: wire.AccountEnrollment(
        username: username.trim(),
        password: password,
        invitation: code.trim(),
      ),
    );
    return result.recoveryCode;
  }

  Future<String> recover(String username, String password, String code) async {
    final result = await _calls.recoverAccount(
      body: wire.AccountRecovery(
        username: username.trim(),
        password: password,
        recoveryCode: code.trim(),
      ),
    );
    return result.recoveryCode;
  }
}
