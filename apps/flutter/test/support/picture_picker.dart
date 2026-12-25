import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';

class PicturePicker extends FilePicker {
  PicturePicker(this.bytes);
  Uint8List? bytes;
  final asked = <FileType>[];

  @override
  Future<FilePickerResult?> pickFiles({
    String? dialogTitle,
    String? initialDirectory,
    FileType type = FileType.any,
    List<String>? allowedExtensions,
    void Function(FilePickerStatus)? onFileLoading,
    bool? allowCompression,
    int compressionQuality = 0,
    bool allowMultiple = false,
    bool withData = false,
    bool withReadStream = false,
    bool lockParentWindow = false,
    bool readSequential = false,
  }) async {
    asked.add(type);
    return switch (bytes) {
      final found? => FilePickerResult([
        PlatformFile(name: 'picture.png', size: found.length, bytes: found),
      ]),
      null => null,
    };
  }
}
