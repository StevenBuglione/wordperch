import 'api.dart';
import 'discovery.dart' show items;

/// The reader vault returns status only. Neither keys nor handles are
/// presentation data. Display tokens can read status but cannot mutate.
class VaultEntry {
  VaultEntry._(Json v)
    : _handle = v['handle'] as String,
      kind = v['kind'] as String,
      provider = v['provider'] as String,
      title = v['title'] as String,
      state = v['state'] as String,
      lastUsed = v['lastUsedAt'] as int?,
      label = v['label'] as String?;
  final String _handle, kind, provider, title, state;
  final String? label;
  final int? lastUsed;
  bool get kavita => kind == 'library' && provider == 'kavita';
  String get status => switch (state) {
    'expired' => 'Expired',
    'needs_relink' => 'Needs relinking',
    'linked' => 'Linked',
    _ => 'Unavailable',
  };
}

class VaultList {
  VaultList(Json data)
    : _entries = items(data, 'credentials').map(VaultEntry._).toList(),
      acceptsKavita = items(data, 'slots').any(
        (s) =>
            s['kind'] == 'library' &&
            s['provider'] == 'kavita' &&
            s['method'] == 'api_key',
      );
  final List<VaultEntry> _entries;
  final bool acceptsKavita;
  VaultEntry? get kavita => _entries.where((e) => e.kavita).firstOrNull;

  // The offered account can have a different name to its vault slot.
  List<VaultEntry> retired(List<Json> accounts) => _entries
      .where(
        (secret) =>
            secret.kind == 'intelligence' &&
            !accounts.any(
              (a) =>
                  a['provider'] == secret.provider ||
                  a['credential'] == 'intelligence/${secret.provider}',
            ),
      )
      .toList();
}

class ReaderVault {
  const ReaderVault(this.api, this.reader);
  final Api api;
  final String reader;
  Future<VaultList> list() async =>
      VaultList(await api.get(Operation.listCredentials, reader: reader));
  Future<void> linkKavita(VaultList seen, String key) async {
    if (api.isDisplay || !seen.acceptsKavita) {
      throw const ApiFailure(403, 'reader_required');
    }
    if (key.trim().isEmpty) throw const ApiFailure(400, 'invalid_credential');
    await api.call(
      Operation.linkCredential,
      reader: reader,
      path: const {'kind': 'library', 'provider': 'kavita'},
      body: {'secret': key.trim()},
    );
  }

  Future<void> remove(VaultEntry entry) async {
    if (api.isDisplay ||
        (!entry.kavita && entry.kind != 'intelligence') ||
        !RegExp(r'^[a-zA-Z0-9_-]{1,64}$').hasMatch(entry._handle)) {
      throw const ApiFailure(403, 'reader_required');
    }
    await api.call(
      Operation.removeCredential,
      reader: reader,
      path: {'handle': entry._handle},
    );
    if (entry.kavita) await api.forgetRevokedSession();
  }
}
