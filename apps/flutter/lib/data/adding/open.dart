import 'package:flutter/foundation.dart' show VoidCallback;

import '../api.dart';
import '../offline/platform_store.dart';
import '../offline/storage.dart' show ownerKey;
import 'door.dart';
import 'files_device.dart'
    if (dart.library.js_interop) 'files_web.dart'
    as host;
import 'queue.dart';
import 'shown.dart';

export 'files_device.dart'
    if (dart.library.js_interop) 'files_web.dart'
    show forgetAddingFiles;

AddingQueue openAdding(
  Api api,
  String reader,
  AddingDoor door, {
  VoidCallback? arrived,
}) {
  final owner = ownerKey(api.server, reader, display: false);
  return AddingQueue(
    door,
    host.addingFiles(owner),
    ShownArrivals(platformStore(), owner),
    arrived: arrived,
  );
}
