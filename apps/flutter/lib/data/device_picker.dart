import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

import '../domain/reader_font.dart';
import 'api.dart';

Future<Uint8List?> pickFont() => _pick(
  ['ttf', 'otf', 'woff', 'woff2'],
  FontCatalog.maxFileBytes,
  'font_too_large',
);
Future<Uint8List?> pickArchive() =>
    _pick(['zip', 'json'], 32 * 1024 * 1024, 'request_too_large');

Future<Uint8List?> _pick(
  List<String> extensions,
  int maxBytes,
  String reason,
) async {
  final result = await FilePicker.platform.pickFiles(
    type: FileType.custom,
    allowedExtensions: extensions,
    withReadStream: true,
  );
  if (result == null) return null;
  final file = result.files.single;
  final large = ApiFailure(413, reason);
  if (file.size > maxBytes) throw large;
  final stream = file.readStream;
  if (stream == null) return file.bytes;
  final buffer = BytesBuilder(copy: false);
  await for (final chunk in stream) {
    if (buffer.length + chunk.length > maxBytes) throw large;
    buffer.add(chunk);
  }
  return buffer.takeBytes();
}
