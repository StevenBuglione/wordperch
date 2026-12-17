import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;

typedef PrivacyState = ({bool blocked, int revision});

class BookPrivacy {
  const BookPrivacy(this.api, this.reader, this.book);
  final Api api;
  final String reader, book;
  void _guard() {
    if (api.isDisplay) throw const ApiFailure(403, 'reader_required');
  }

  Future<PrivacyState> read() async {
    _guard();
    final state = await ApiCalls(
      api,
    ).readerIntelligence(book: book, reader: reader);
    return (
      revision: state.bookRevision ?? 0,
      blocked: state.bookPrivate ?? false,
    );
  }

  /// A missing or malformed confirmation requires a fresh read. Never retry
  /// the write, since a later decision may belong to another device.
  Future<PrivacyState> toggle(PrivacyState previous) async {
    _guard();
    final next = !previous.blocked;
    final reply = await ApiCalls(api).changeBookPrivacy(
      id: book,
      reader: reader,
      body: wire.BookPrivacy(revision: previous.revision, private: next),
    );
    if (reply.revision != previous.revision + 1 || reply.private != next) {
      throw const ApiFailure(502, 'invalid_privacy_receipt');
    }
    return (revision: previous.revision + 1, blocked: next);
  }
}
