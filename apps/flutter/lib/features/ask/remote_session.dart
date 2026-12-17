/// Simulates the phone boundary. Only the exact previewed question can cross it.
class RemoteSession {
  String _draft = '';
  String? _preview;
  bool connected = false;
  String get draft => _draft;
  set draft(String value) {
    if (_draft != value) _preview = null;
    _draft = value;
  }

  String? get preview => _preview;
  void review() {
    if (connected && draft.trim().isNotEmpty) _preview = draft.trim();
  }

  String? consume() {
    if (!connected || _preview == null || draft.trim() != _preview) return null;
    final result = _preview;
    clear();
    return result;
  }

  void clear() {
    _draft = '';
    _preview = null;
  }

  void disconnect() {
    connected = false;
    clear();
  }
}

enum RemoteView { invite, connected, consent, compose, confirm, passage, study }
