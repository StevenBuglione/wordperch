import '../domain/settings_map.dart' show ServerStanding;
import 'admin_door.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show ClaimRequest;
import 'catalog.dart';
import 'offline/signed_out.dart';
import 'sign_in_result.dart';

class Access {
  Access(this.api, {required this.browser, this.navigate, String? result})
    : _result = result;
  final void Function(Uri)? navigate;
  String? _result;
  String? takeResult(String provider) {
    final code = _result;
    _result = null;
    return signInResult(code, provider);
  }

  final Api api;
  final bool browser;
  String? agentCode;
  String? takeAgentCode() {
    final code = agentCode;
    agentCode = null;
    return code;
  }

  Future<ReaderIdentity?> restore() async {
    final response = await api.call(
      api.isDisplay ? Operation.currentDisplay : Operation.currentOwner,
      allow: {401, 403},
    );
    if (response.status == 401) await leaveIfSignedOutRemotely(api);
    if (response.status != 200) return null;
    final profile = response.object;
    if (profile['role'] == 'instance_administrator') return null;
    return ReaderIdentity.fromJson(
      api.isDisplay ? {...profile, 'role': 'display'} : profile,
    );
  }

  bool get holdsOwner => !api.isDisplay;
  Future<bool>? _administers;
  Future<bool> get administers =>
      _administers ??= owner().then((overview) => overview != null);

  Future<Json?> owner() async {
    if (!holdsOwner) return null;
    final response = await api.call(Operation.adminOverview, allow: {401, 403});
    final overview = response.status == 200 ? response.object : null;
    _administers = Future.value(overview != null);
    return overview;
  }

  Future<ServerStanding> standing() async {
    if (!holdsOwner) return const ServerStanding();
    Future<T?> attempt<T>(Future<T?> Function() ask) async {
      try {
        return await ask();
      } on Object catch (_) {
        return null;
      }
    }

    final (open, held) = await (
      attempt(() => administers),
      attempt(AdminDoor(api).access),
    ).wait;
    return ServerStanding(
      open: open ?? false,
      linked: held?.linked ?? false,
      unclaimed: held?.unclaimed ?? false,
      appointed: held?.appointedUntil != null,
    );
  }

  Future<OwnerEntry> recover(String code, {bool remember = false}) async {
    if (!holdsOwner) throw const ApiFailure(403, 'reader_required');
    final reply = await api.call(
      Operation.claimInstallation,
      body: ClaimRequest(
        code: code,
        name_: 'Owner',
        remember: remember ? true : null,
      ).toJson(),
      allow: {400, 401, 409, 422, 429},
    );
    return switch (reply.status) {
      401 => OwnerEntry.refused,
      409 => OwnerEntry.unissued,
      429 => OwnerEntry.limited,
      400 || 422 => OwnerEntry.malformed,
      _ => OwnerEntry.entered,
    };
  }

  Future<void> claim(String name, String code) async {
    await ApiCalls(api).claimInstallation(
      body: ClaimRequest(name_: name.trim(), code: code.trim()),
    );
  }

  Future<Entrance> entrance() async {
    final needsOwner = await Accounts(api).status() == 'claim_required';
    if (needsOwner) return const Entrance(form: AccessForm.claim);
    final overview = await owner();
    final methods = await ApiCalls(api).signInMethods();
    return Entrance(
      form: AccessForm.signIn,
      admin: overview != null,
      resumeSetup: overview != null && overview['readers'] == 0,
      oidc: methods.oidc?.name_,
    );
  }

  Uri get provider =>
      api.address(Operation.startOidcSignIn, query: {'intent': 'sign-in'});
}

Future<String?> libraryName(Api api) async {
  try {
    final name = (await api.get(Operation.showcase))['name'];
    return name is String && name.trim().isNotEmpty ? name.trim() : null;
  } on ApiFailure {
    return null;
  }
}

String serverPlace(Uri server) =>
    '${server.authority}${server.path == '/' ? '' : server.path}';

enum OwnerEntry { entered, refused, unissued, limited, malformed }

final _serverCode = RegExp(r'(?<![\w-])[\w-]{43}(?![\w-])');
String? serverCode(String entry) =>
    _serverCode.firstMatch(entry)?.group(0) ??
    _serverCode.firstMatch(entry.replaceAll(RegExp(r'\s+'), ''))?.group(0);

enum AccessForm { claim, signIn }

class Entrance {
  const Entrance({
    required this.form,
    this.admin = false,
    this.resumeSetup = false,
    this.oidc,
  });
  final AccessForm form;
  final bool admin, resumeSetup;
  final String? oidc;
}
