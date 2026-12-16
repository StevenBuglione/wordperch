import 'dart:typed_data';
import 'package:file_picker/file_picker.dart';
import '../domain/reader_font.dart';
import 'api.dart';

Future<Uint8List?> pickFont() async {
  final result = await FilePicker.platform.pickFiles(
    type: FileType.custom,
    allowedExtensions: ['ttf', 'otf', 'woff', 'woff2'],
    withReadStream: true,
  );
  if (result == null) return null;
  final file = result.files.single;
  const large = ApiFailure(413, 'font_too_large');
  if (file.size > FontCatalog.maxFileBytes) throw large;
  final stream = file.readStream;
  if (stream == null) return file.bytes;
  final buffer = BytesBuilder(copy: false);
  await for (final chunk in stream) {
    if (buffer.length + chunk.length > FontCatalog.maxFileBytes) throw large;
    buffer.add(chunk);
  }
  return buffer.takeBytes();
}
