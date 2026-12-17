import 'dart:typed_data';
export 'external_download.dart'
    if (dart.library.js_interop) 'web_download.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';
import 'catalog.dart';

/// A ticket is for one known download on this server. Don't navigate to an
/// arbitrary URL from a response or persist the ticket with reader state.
class ReaderExports {
  const ReaderExports(this.api);
  final Api api;

  ApiCalls get _calls => ApiCalls(api);

  Uri _target(
    ExportLink response,
    Operation op, [
    Map<String, String> path = const {},
  ]) {
    final raw = response.path;
    final expected = op.path
        .substring(1)
        .replaceAllMapped(RegExp(r'\{(\w+)\}'), (m) => path[m[1]]!);
    final prefix = '$expected?ticket=';
    if (raw.startsWith(prefix)) {
      final token = raw.substring(prefix.length);
      if (RegExp(r'^[A-Za-z0-9_-]{43}$').hasMatch(token)) {
        return api.address(op, path: path, query: {'ticket': token});
      }
    }
    throw const ApiFailure(502, 'invalid_response');
  }

  Future<Uri> original(CatalogBook book) async {
    if (book.loan != null || api.isDisplay) {
      throw const ApiFailure(403, 'download_disabled');
    }
    final copy = await _calls.prepareBook(id: book.id);
    return _target(
      await _calls.originalLink(edition: copy.editionId),
      Operation.getOriginalEpub,
      {'edition': copy.editionId},
    );
  }

  Future<Json> restore(Uint8List file) async =>
      (await api.call(Operation.postMeImport, archive: file)).object;
  Future<Uri> archive(Json options) async => _target(
    await _calls.readerExportLink(body: ExportOptions.fromJson(options)),
    Operation.readerExport,
  );
  Future<Uri> highlights(Json request) async => _target(
    await _calls.readerHighlightExportLink(
      body: HighlightExportRequest.fromJson(request),
    ),
    Operation.readerHighlightExport,
  );
}
