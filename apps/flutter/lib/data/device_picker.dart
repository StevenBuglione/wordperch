import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

import '../domain/reader_font.dart';
import 'device_files.dart';

const fontExtensions = ['ttf', 'otf', 'woff', 'woff2'];

Future<Uint8List?> pickFont() =>
    _pick(fontExtensions, FontCatalog.maxFileBytes, 'font_too_large');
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
  try {
    return await readDeviceFile(result.files.single, maxBytes, reason: reason);
  } finally {
    await forgetPickedCopies(result.files);
  }
}
