import 'package:file_picker/file_picker.dart';

import '../api.dart';

const recordsFile = 'wordperch-diagnostics.jsonl.gz';

Future<void> keepRecordsFile(Reply reply) async {
  await FilePicker.platform.saveFile(fileName: recordsFile, bytes: reply.bytes);
}
