import '../device_storage.dart';
import 'book_files.dart';
import 'book_files_host.dart'
    if (dart.library.js_interop) 'book_files_web.dart'
    as disk;
import 'storage.dart';
import 'storage_host.dart'
    if (dart.library.js_interop) 'storage_web.dart'
    as host;

QueueStore? platformStore() => DeviceStorage.ephemeral == null && host.available
    ? host.PlatformStore()
    : null;

BookFiles platformFiles() => DeviceStorage.ephemeral == null
    ? disk.DeviceFiles()
    : throw StateError('No device files in an isolated session');
