import 'solid_glass_native.dart'
    if (dart.library.js_interop) 'solid_glass_web.dart'
    as platform;

Future<bool> systemWantsSolidGlass() => platform.ask();
