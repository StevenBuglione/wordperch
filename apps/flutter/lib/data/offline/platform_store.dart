import 'storage.dart';
import 'storage_host.dart'
    if (dart.library.js_interop) 'storage_web.dart'
    as host;

QueueStore? platformStore() => host.available ? host.PlatformStore() : null;
