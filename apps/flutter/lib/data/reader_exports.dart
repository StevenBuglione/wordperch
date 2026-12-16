import 'package:url_launcher/url_launcher.dart';
import 'api.dart';
import 'catalog.dart';

/// A ticket is for one known download on this server. Don't navigate to an
/// arbitrary URL from a response or persist the ticket with reader state.
class ReaderExports {
  const ReaderExports(this.api);
  final Api api;

  Uri _target(
    Json response,
    Operation op, [
    Map<String, String> path = const {},
  ]) {
    final raw = response['path'];
    final expected = op.path
        .substring(1)
        .replaceAllMapped(RegExp(r'\{(\w+)\}'), (m) => path[m[1]]!);
    final prefix = '$expected?ticket=';
    if (raw is String && raw.startsWith(prefix)) {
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
    final copy = await api.get(Operation.prepareBook, path: {'id': book.id});
    final path = {'edition': copy['editionId'] as String};
    return _target(
      await api.get(Operation.originalLink, path: path),
      Operation.getOriginalEpub,
      path,
    );
  }

  Future<Uri> archive(Json options) async => _target(
    await api.get(Operation.readerExportLink, body: options),
    Operation.readerExport,
  );
  Future<Uri> highlights(Json request) async => _target(
    await api.get(Operation.readerHighlightExportLink, body: request),
    Operation.readerHighlightExport,
  );
}

Future<void> openDownload(Uri target) async {
  if (!await launchUrl(
    target,
    mode: LaunchMode.externalApplication,
    webOnlyWindowName: '_self',
  )) {
    throw const ApiFailure(0, 'open_failed');
  }
}
