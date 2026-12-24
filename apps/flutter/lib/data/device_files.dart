import 'dart:io';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

import '../domain/wire_values.dart' show ApiFailure;

Future<List<PlatformFile>> chooseDeviceFiles({
  bool several = false,
  bool pictures = false,
}) async {
  final result = await FilePicker.platform.pickFiles(
    allowMultiple: several,
    type: pictures ? FileType.image : FileType.any,
    compressionQuality: pictures && Platform.isIOS ? 90 : 0,
    withReadStream: true,
  );
  return result?.files ?? const [];
}

Future<Uint8List> readDeviceFile(
  PlatformFile file,
  int limit, {
  String reason = 'request_too_large',
}) async {
  final large = ApiFailure(413, reason);
  if (file.size > limit) throw large;
  final stream = file.readStream;
  if (stream == null) return file.bytes ?? Uint8List(0);
  final buffer = BytesBuilder(copy: false);
  await for (final chunk in stream) {
    if (buffer.length + chunk.length > limit) throw large;
    buffer.add(chunk);
  }
  return buffer.takeBytes();
}

Future<void> forgetPickedCopies(Iterable<PlatformFile> files) async {
  if (!Platform.isIOS && !Platform.isAndroid) return;
  for (final file in files) {
    final path = file.path;
    if (path == null) continue;
    try {
      await File(path).delete();
    } on FileSystemException {
      continue;
    }
  }
}
