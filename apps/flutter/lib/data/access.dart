import 'sign_in_result.dart';
import 'api.dart';
import 'catalog.dart';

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
    await api.call(
      Operation.claimInstallation,
      body: {'name': name.trim(), 'code': code.trim()},
    );
  }

  Future<Entrance> entrance() async {
    final needsOwner = await Accounts(api).status() == 'claim_required';
    if (needsOwner) {
      return Entrance(form: browser ? AccessForm.claim : AccessForm.wait);
    }
    final caps = await api.get(Operation.capabilities);
    final admin = await owner() != null;
    if (caps['libraryConfigured'] != true) {
      return Entrance(
        form: !browser
            ? AccessForm.wait
            : admin
            ? AccessForm.connect
            : AccessForm.recover,
        admin: admin,
      );
    }
    final methods = await api.get(Operation.signInMethods);
    final enabled = methods['kavita'] != false;
    return Entrance(
      form: enabled ? AccessForm.password : AccessForm.external,
      admin: admin,
      kavita: enabled,
      oidc: (methods['oidc'] as Json?)?['name'] as String?,
    );
  }

  Uri get provider =>
      api.address(Operation.startOidcSignIn, query: {'intent': 'sign-in'});
}

enum AccessForm { claim, recover, connect, password, key, external, wait }

class Entrance {
  const Entrance({
    required this.form,
    this.admin = false,
    this.kavita = false,
    this.oidc,
  });
  final AccessForm form;
  final bool admin, kavita;
  final String? oidc;
}
