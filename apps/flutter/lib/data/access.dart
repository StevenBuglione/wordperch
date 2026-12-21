import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show ClaimRequest;
import 'catalog.dart';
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

  Future<ReaderIdentity?> restore() async {
    final response = await api.call(
      api.isDisplay ? Operation.currentDisplay : Operation.currentOwner,
      allow: {401, 403},
    );
    if (response.status != 200) return null;
    final profile = response.object;
    if (profile['role'] == 'instance_administrator') return null;
    return ReaderIdentity.fromJson(
      api.isDisplay ? {...profile, 'role': 'display'} : profile,
    );
  }

  Future<Json?> owner() async {
    if (!browser || api.isDisplay) return null;
    final response = await api.call(Operation.adminOverview, allow: {401, 403});
    return response.status == 200 ? response.object : null;
  }

  Future<void> claim(String name, String code) async {
    await ApiCalls(api).claimInstallation(
      body: ClaimRequest(name_: name.trim(), code: code.trim()),
    );
  }

  Future<Entrance> entrance() async {
    final needsOwner = await Accounts(api).status() == 'claim_required';
    if (needsOwner) {
      return Entrance(form: browser ? AccessForm.claim : AccessForm.wait);
    }
    final calls = ApiCalls(api);
    final caps = await calls.capabilities();
    final admin = await owner() != null;
    final methods = await calls.signInMethods();
    final local = methods.wordPerch == true;
    if (!caps.libraryConfigured && !local && methods.oidc == null) {
      return Entrance(
        form: !browser
            ? AccessForm.wait
            : admin
            ? AccessForm.connect
            : AccessForm.recover,
        admin: admin,
      );
    }
    final enabled = caps.libraryConfigured && methods.kavita != false;
    return Entrance(
      form: local
          ? AccessForm.wordPerch
          : enabled
          ? AccessForm.password
          : AccessForm.external,
      wordPerch: local,
      admin: admin,
      kavita: enabled,
      oidc: methods.oidc?.name_,
    );
  }

  Uri get provider =>
      api.address(Operation.startOidcSignIn, query: {'intent': 'sign-in'});
}

enum AccessForm {
  claim,
  recover,
  connect,
  wordPerch,
  password,
  key,
  external,
  wait,
}

class Entrance {
  const Entrance({
    required this.form,
    this.admin = false,
    this.kavita = false,
    this.wordPerch = false,
    this.oidc,
  });
  final AccessForm form;
  final bool admin, kavita, wordPerch;
  final String? oidc;
}
