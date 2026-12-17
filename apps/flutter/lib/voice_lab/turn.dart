import 'dart:async';
import '../data/api.dart';
import 'vocabulary.dart';

enum _Stage { fresh, preparing, ready, saving, verified, closed }

enum Receipt {
  none,
  unconfirmed,
  verified,
  unavailable,
  removalUnknown,
  removed,
}

typedef _Mark = ({
  String id,
  String book,
  String href,
  int offset,
  String excerpt,
  int? chapter,
  int createdAt,
});

/// One grant and one fixed sample anchor. Only this object sees the grant.
/// Receiving a transcript can never supply a reader, location or operation ID.
class BookmarkTurn {
  BookmarkTurn(this._api, this._reader, this._book);
  final Api _api;
  final String _reader, _book;
  static final _uuid = RegExp(
    r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
  );
  static const excerpt = 'Mara left the old iron key with Jory by the river.';
  _Stage _stage = _Stage.fresh;
  String? _grant, _retained;
  _Mark? _reported;
  bool _checking = false;
  Receipt _receipt = Receipt.none;
  Receipt get receipt => _receipt;
  Future<Reply> _call(Operation op, String token, {int? seconds}) => _api.call(
    op,
    path: {'id': _book},
    body: {'operationId': token},
    requestTimeout: seconds == null ? null : Duration(seconds: seconds),
  );
  void stop() {
    _stage = _Stage.closed;
  }

  bool withdraw(String text) {
    if (_stage != _Stage.ready || !withdrawal(text)) return false;
    stop();
    return true;
  }

  Future<void> cancelPending() async {
    final token = _grant;
    if (_stage != _Stage.closed || token == null) return;
    _grant = null;
    try {
      await _call(Operation.cancelVoiceBookmark, token, seconds: 2);
    } catch (_) {
      /* The server also expires this grant. */
    }
  }

  Future<bool> prepare() async {
    if (_stage != _Stage.fresh || _api.isDisplay) return false;
    _stage = _Stage.preparing;
    try {
      final result = await _api.get(
        Operation.prepareVoiceBookmark,
        path: {'id': _book},
        body: {'readerId': _reader},
      );
      final id = result['operationId'];
      if (id is! String || !_uuid.hasMatch(id)) return false;
      _grant = id;
      if (_stage != _Stage.preparing) return false;
      _stage = _Stage.ready;
      return true;
    } finally {
      if (_stage != _Stage.ready) {
        stop();
        await cancelPending();
      }
    }
  }

  bool _unavailable() {
    _receipt = Receipt.unavailable;
    _reported = null;
    _retained = null;
    return false;
  }

  _Mark? _match(Json row, String token) {
    if (row['id'] != token ||
        row['bookId'] != _book ||
        row['href'] != 'a.xhtml' ||
        row['offset'] is! int ||
        row['offset'] != 0 ||
        row['excerpt'] != excerpt ||
        row['chapter'] is! int? ||
        (row.containsKey('createdAt') && row['createdAt'] is! int)) {
      return null;
    }
    return (
      id: token,
      book: _book,
      href: 'a.xhtml',
      offset: 0,
      excerpt: excerpt,
      chapter: row['chapter'] as int?,
      createdAt: row['createdAt'] as int? ?? 0,
    );
  }

  Future<bool> _read(String token, _Stage expected) async {
    final Reply response;
    try {
      response = await _call(
        Operation.receiptVoiceBookmark,
        token,
        seconds: expected == _Stage.closed ? 8 : null,
      );
    } on ApiFailure catch (e) {
      if (_stage == expected && e.status >= 400 && e.status < 500) {
        _unavailable();
      }
      rethrow;
    }
    if (_stage != expected) return false;
    final row = _match(response.object, token);
    if (row == null || (_reported != null && row != _reported)) {
      return _unavailable();
    }
    _receipt = Receipt.verified;
    _reported = null;
    return true;
  }

  Future<bool> save(String text) async {
    final token = _grant;
    if (_stage != _Stage.ready || token == null) return false;
    _stage = _Stage.saving;
    try {
      if (!saveRequest(text)) return false;
      _retained = token;
      _receipt = Receipt.unconfirmed;
      Json? added;
      try {
        added = (await _call(Operation.commitVoiceBookmark, token)).object;
      } catch (e) {
        if (e is ApiFailure && !e.unavailable) {
          if (_stage == _Stage.saving) _unavailable();
          rethrow;
        }
        // A lost commit permits one read, never a second write.
      }
      if (_stage != _Stage.saving) return false;
      if (added != null) {
        _reported = _match(added, token);
        if (_reported == null) return _unavailable();
      }
      if (!await _read(token, _Stage.saving) || _stage != _Stage.saving) {
        return false;
      }
      _grant = null;
      _stage = _Stage.verified;
      return true;
    } finally {
      if (_stage != _Stage.verified) {
        stop();
        await cancelPending();
      }
    }
  }

  Future<bool> checkSaved() async {
    final token = _retained;
    if (_stage != _Stage.closed ||
        _receipt != Receipt.unconfirmed ||
        _checking ||
        token == null) {
      return false;
    }
    _checking = true;
    try {
      return await _read(token, _Stage.closed);
    } finally {
      _checking = false;
    }
  }

  Future<bool> undo() async {
    final token = _retained;
    if (_stage != _Stage.closed ||
        _receipt != Receipt.verified ||
        _checking ||
        token == null) {
      return false;
    }
    _retained = null;
    _receipt = Receipt.removalUnknown;
    final result = await _call(Operation.undoVoiceBookmark, token, seconds: 8);
    if (result.status != 204) {
      throw ApiFailure(result.status, 'undo_unconfirmed');
    }
    _receipt = Receipt.removed;
    return true;
  }

  bool acceptsReply(String text) =>
      _stage == _Stage.verified && confirmation(text);
}
