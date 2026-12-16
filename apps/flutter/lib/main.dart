// The comparison host is web-only. The packaged web client has its own
// entry point and bootstrap in tools/dev/flutter-reader.
import 'native_main.dart' if (dart.library.js_interop) 'playground.dart' as app;

void main() => app.main();
