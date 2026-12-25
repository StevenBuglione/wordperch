import 'dart:async';
import 'dart:typed_data';

import 'package:url_launcher/url_launcher.dart';

import '../domain/chosen_files.dart';
import '../domain/free_models_page.dart';
import 'device_files.dart';

Future<Uint8List?> pickFile(String accept, int limit) async {
  final files = await chooseDeviceFiles();
  if (files.isEmpty) return null;
  try {
    final file = files.single;
    checkChosen(file.name, file.size, acceptedExtensions(accept), limit);
    return await readDeviceFile(file, limit);
  } finally {
    await forgetPickedCopies(files);
  }
}

Future<Uint8List?> pickPicture() async {
  final files = await chooseDeviceFiles(pictures: true);
  if (files.isEmpty) return null;
  try {
    return await readDeviceFile(files.single, maxPictureBytes);
  } finally {
    await forgetPickedCopies(files);
  }
}

Future<Uint8List?> pickPictureFile() async {
  final files = await chooseDeviceFiles();
  if (files.isEmpty) return null;
  try {
    return await readDeviceFile(files.single, maxPictureBytes);
  } finally {
    await forgetPickedCopies(files);
  }
}

void openFreeModels() =>
    unawaited(launchUrl(freeModelsPage, mode: LaunchMode.externalApplication));
