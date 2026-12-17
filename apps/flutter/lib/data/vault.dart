import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

/// The reader vault returns status only. Neither keys nor handles are
/// presentation data. Display tokens can read status but cannot mutate.
class VaultEntry {
  VaultEntry._(CredentialStatus v)
    : _handle = v.handle,
      kind = v.kind.wire,
      provider = v.provider,
      title = v.title,
      state = v.state.wire,
      lastUsed = v.lastUsedAt,
      label = v.label;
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
  VaultList(CredentialList data)
    : _entries = data.credentials.map(VaultEntry._).toList(),
      acceptsKavita = data.slots.any(
        (s) =>
            s.kind == CredentialSlotKind.library &&
            s.provider == 'kavita' &&
            s.method == CredentialSlotMethod.apiKey,
      );
  final List<VaultEntry> _entries;
  final bool acceptsKavita;
  VaultEntry? get kavita => _entries.where((e) => e.kavita).firstOrNull;

  // The offered account can have a different name to its vault slot.
  List<VaultEntry> retired(List<AiConnection> accounts) => _entries
      .where(
        (secret) =>
            secret.kind == 'intelligence' &&
            !accounts.any(
              (a) =>
                  a.provider == secret.provider ||
                  a.credential == 'intelligence/${secret.provider}',
            ),
      )
      .toList();
}

class ReaderVault {
  const ReaderVault(this.api, this.reader);
  final Api api;
  final String reader;
  Future<VaultList> list() async =>
      VaultList(await ApiCalls(api).listCredentials(reader: reader));
  Future<void> linkKavita(VaultList seen, String key) async {
    if (api.isDisplay || !seen.acceptsKavita) {
      throw const ApiFailure(403, 'reader_required');
    }
    if (key.trim().isEmpty) throw const ApiFailure(400, 'invalid_credential');
    await ApiCalls(api).linkCredential(
      reader: reader,
      kind: 'library',
      provider: 'kavita',
      body: CredentialInput(secret: key.trim()),
    );
  }

  Future<void> remove(VaultEntry entry) async {
    if (api.isDisplay ||
        (!entry.kavita && entry.kind != 'intelligence') ||
        !RegExp(r'^[a-zA-Z0-9_-]{1,64}$').hasMatch(entry._handle)) {
      throw const ApiFailure(403, 'reader_required');
    }
    await ApiCalls(api).removeCredential(reader: reader, handle: entry._handle);
    if (entry.kavita) await api.forgetRevokedSession();
  }
}
